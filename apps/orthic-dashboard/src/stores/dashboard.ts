/**
 * Dashboard Store - Zustand state management for custom dashboards
 *
 * Manages:
 * - Project CRUD operations (folders for dashboards)
 * - Dashboard CRUD operations
 * - Panel CRUD within dashboards
 * - Row/Group management (Grafana Row style)
 * - Time range and refresh settings
 * - Grafana-compatible import/export
 * - Backend API persistence
 */

import { create } from 'zustand';
import toast from 'react-hot-toast';
import i18n from '@/i18n';
import {
  Dashboard,
  Panel,
  PanelQuery,
  PanelType,
  DashboardTimeSettings,
  TimeRangePreset,
  createDashboard,
  createPanel,
} from '@/types/dashboard';
import {
  Project,
  ProjectDashboard,
  GrafanaDashboard,
  BuiltInDashboardType,
  DashboardElement,
  RowElement,
  PanelElement,
  createProject,
  createProjectDashboard,
} from '@/types/dashboard';
import {
  BuiltInDashboardId,
  cloneBuiltInDashboardPanels,
} from '@/types/dashboard';
import {
  exportToGrafana,
  importFromGrafana,
  validateGrafanaDashboard,
} from '@/utils/grafanaCompat';
import {
  compressDashboardContent,
  smartDecompress,
  getCompressionRatio,
} from '@/utils/compression';
import {
  dashboardProjectsApi,
  dashboardsApi,
  DashboardProject as ApiDashboardProject,
  Dashboard as ApiDashboard,
  DashboardContent,
} from '@/api/dashboard';

// ==================== State Types ====================

interface DashboardState {
  // State
  projects: Project[];
  dashboards: (Dashboard | ProjectDashboard)[];
  currentDashboardId: string | null;
  currentProjectId: string | null;
  isEditing: boolean;
  isLoading: boolean;
  error: string | null;
  lastFetchedDashboardId: string | null; // Track last fetched dashboard to avoid re-fetch

  // Reset all state to initial values (called on logout)
  reset: () => void;

  // Computed (via getters)
  getCurrentDashboard: () => Dashboard | ProjectDashboard | null;
  getCurrentProject: () => Project | null;
  getDashboardsByProject: (projectId: string) => ProjectDashboard[];

  // API sync
  fetchProjects: () => Promise<void>;
  fetchDashboards: (projectId?: string) => Promise<void>;
  fetchDashboard: (id: string) => Promise<Dashboard | ProjectDashboard | null>;

  // Project CRUD
  createProject: (name: string, description?: string) => Promise<Project>;
  updateProject: (id: string, updates: Partial<Project>) => Promise<void>;
  deleteProject: (id: string) => Promise<void>;
  setCurrentProject: (id: string | null) => void;

  // Dashboard CRUD
  createDashboard: (title: string) => Dashboard;
  createDashboardInProject: (projectId: string, title: string) => Promise<ProjectDashboard>;
  updateDashboard: (id: string, updates: Partial<Dashboard>) => void;
  saveDashboard: (id: string) => Promise<Dashboard | ProjectDashboard | undefined>;
  deleteDashboard: (id: string) => Promise<void>;
  duplicateDashboard: (id: string) => Promise<Dashboard | null>;
  moveDashboardToProject: (dashboardId: string, projectId: string) => void;
  setCurrentDashboard: (id: string | null) => void;

  // Clone Built-in Dashboard
  cloneBuiltInDashboard: (builtInType: BuiltInDashboardType, projectId: string) => Promise<ProjectDashboard | null>;

  // Panel CRUD
  addPanel: (dashboardId: string, type: PanelType, title: string, panelData?: Partial<Panel>) => Panel | null;
  updatePanel: (dashboardId: string, panelId: string, updates: Partial<Panel>) => void;
  deletePanel: (dashboardId: string, panelId: string) => void;
  duplicatePanel: (dashboardId: string, panelId: string) => Panel | null;
  movePanel: (dashboardId: string, panelId: string, gridPos: Panel['gridPos']) => void;
  swapPanelPositions: (dashboardId: string, panelId1: string, panelId2: string) => void;
  getPanel: (dashboardId: string, panelId: string) => Panel | undefined;


  // Panel Query CRUD
  addQuery: (dashboardId: string, panelId: string, query: PanelQuery) => void;
  updateQuery: (
    dashboardId: string,
    panelId: string,
    queryId: string,
    updates: Partial<PanelQuery>
  ) => void;
  deleteQuery: (dashboardId: string, panelId: string, queryId: string) => void;

  // Time settings
  setTimeSettings: (dashboardId: string, settings: Partial<DashboardTimeSettings>) => void;
  setTimePreset: (dashboardId: string, preset: TimeRangePreset) => void;
  setRefreshInterval: (dashboardId: string, interval: number) => void;

  // Edit mode
  setEditing: (editing: boolean) => void;

  // Import/Export (Native format)
  exportDashboard: (id: string) => string | null;
  importDashboard: (json: string) => Dashboard | null;

  // Grafana-compatible Import/Export
  exportToGrafanaJson: (id: string) => GrafanaDashboard | null;
  importFromGrafanaJson: (json: string, projectId: string) => Promise<ProjectDashboard | null>;

  // Compressed Import/Export
  exportDashboardCompressed: (id: string) => Promise<string | null>;
  importDashboardCompressed: (data: string, projectId?: string) => Promise<Dashboard | ProjectDashboard | null>;
  getExportCompressionInfo: (id: string) => Promise<{ original: number; compressed: number; ratio: number } | null>;

  // New element-based CRUD (Grafana-style unified array)
  addElement: (dashboardId: string, element: DashboardElement, index?: number) => void;
  deleteElement: (dashboardId: string, elementId: string) => void;
  moveElement: (dashboardId: string, fromIndex: number, toIndex: number) => void;
  updateRowElement: (dashboardId: string, rowId: string, updates: Partial<Omit<RowElement, 'type' | 'id'>>) => void;
  updatePanelElement: (dashboardId: string, panelId: string, updates: Partial<Panel>) => void;
  toggleRowElement: (dashboardId: string, rowId: string) => void;
  getElementIndex: (dashboardId: string, elementId: string) => number;
  addPanelElement: (dashboardId: string, panel: Panel, index?: number) => void;
  addRowElement: (dashboardId: string, title: string, index?: number) => void;

  // Grafana-style: Update all element positions from layout and sort by position
  updateLayoutPositions: (dashboardId: string, layout: Array<{ i: string; x: number; y: number; w: number; h: number }>) => void;
}

// ==================== Helper Functions ====================

function findProject(state: DashboardState, id: string): Project | undefined {
  return state.projects.find((p) => p.id === id);
}

function findDashboard(state: DashboardState, id: string): Dashboard | ProjectDashboard | undefined {
  return state.dashboards.find((d) => d.id === id);
}

function findPanel(dashboard: Dashboard | ProjectDashboard, panelId: string): Panel | undefined {
  if (isProjectDashboard(dashboard) && dashboard.elements) {
    const panelElement = dashboard.elements.find(
      (el): el is PanelElement => el.type === 'panel' && el.id === panelId
    );
    return panelElement?.data;
  }
  return dashboard.panels?.find((p: Panel) => p.id === panelId);
}

function isProjectDashboard(dashboard: Dashboard | ProjectDashboard): dashboard is ProjectDashboard {
  return 'projectId' in dashboard;
}

function updateProjectInList(
  projects: Project[],
  id: string,
  updater: (p: Project) => Project
): Project[] {
  return projects.map((p) => (p.id === id ? updater(p) : p));
}

function updateDashboardInList(
  dashboards: (Dashboard | ProjectDashboard)[],
  id: string,
  updater: (d: Dashboard | ProjectDashboard) => Dashboard | ProjectDashboard
): (Dashboard | ProjectDashboard)[] {
  const index = dashboards.findIndex((d) => d.id === id);
  if (index >= 0) {
    // Update existing dashboard
    return dashboards.map((d) => (d.id === id ? updater(d) : d));
  } else {
    // Add new dashboard if it doesn't exist
    // Create a temporary dashboard to pass to updater
    const tempDashboard = { id } as Dashboard | ProjectDashboard;
    const newDashboard = updater(tempDashboard);
    return [...dashboards, newDashboard];
  }
}

/**
 * Grafana-style: Calculate new panel position
 *
 * Grafana's calculateNewPanelGridPos() moves ALL existing panels down
 * by the new panel's height, then places the new panel at y=0.
 *
 * This function just returns the position - the actual moving of panels
 * happens in addPanel/addElement.
 */
function getNextPanelPosition(_dashboard: Dashboard | ProjectDashboard): { x: number; y: number; w: number; h: number } {
  const defaultWidth = 12;   // Default: 1/2 width (12 of 24 columns)
  const defaultHeight = 6;   // Default: 6 rows = 180px

  // Grafana-style: New panels start at top (y=0)
  return { x: 0, y: 0, w: defaultWidth, h: defaultHeight };
}

/**
 * Grafana-style: Move all existing elements down to make room for new element
 *
 * This matches Grafana's calculateNewPanelGridPos() behavior which
 * moves all panels down by the new panel's height.
 */
function moveElementsDown(elements: DashboardElement[], amount: number): DashboardElement[] {
  return elements.map((el) => {
    if (el.type === 'panel') {
      return {
        ...el,
        data: {
          ...el.data,
          gridPos: {
            ...el.data.gridPos,
            y: el.data.gridPos.y + amount,
          },
        },
      };
    } else if (el.type === 'row') {
      return {
        ...el,
        gridPos: {
          ...el.gridPos,
          y: (el.gridPos?.y ?? 0) + amount,
        },
      };
    }
    return el;
  });
}

/**
 * Grafana-style: Sort elements by gridPos (y first, then x)
 * This matches Grafana's sortPanelsByGridPos() function
 */
function sortElementsByGridPos(elements: DashboardElement[]): DashboardElement[] {
  return [...elements].sort((a, b) => {
    const aY = a.type === 'row' ? (a.gridPos?.y ?? 0) : a.data.gridPos.y;
    const bY = b.type === 'row' ? (b.gridPos?.y ?? 0) : b.data.gridPos.y;
    const aX = a.type === 'row' ? (a.gridPos?.x ?? 0) : a.data.gridPos.x;
    const bX = b.type === 'row' ? (b.gridPos?.x ?? 0) : b.data.gridPos.x;

    if (aY === bY) {
      return aX - bX;
    }
    return aY - bY;
  });
}

/**
 * Grafana-style: Get panels belonging to a row (between this row and the next row)
 * This matches Grafana's getRowPanels() function
 *
 * @param elements - The elements array (sorted by gridPos)
 * @param rowIndex - Index of the row in the elements array
 * @returns Array of panel elements that belong to this row
 */
function getRowPanels(elements: DashboardElement[], rowIndex: number): PanelElement[] {
  const panelsBelowRow = elements.slice(rowIndex + 1);
  const nextRowIndex = panelsBelowRow.findIndex((el) => el.type === 'row');

  // Take all panels up to next row, or all panels if there are no other rows
  const rowElements = panelsBelowRow.slice(0, nextRowIndex >= 0 ? nextRowIndex : panelsBelowRow.length);

  // Filter to only panels
  return rowElements.filter((el): el is PanelElement => el.type === 'panel');
}

// Convert API project to local Project type
function apiProjectToLocal(apiProject: ApiDashboardProject): Project {
  return {
    id: apiProject.id,
    name: apiProject.name,
    description: apiProject.description ?? undefined,
    createdAt: apiProject.created_at,
    updatedAt: apiProject.updated_at,
  };
}

// Convert API dashboard to local Dashboard type
function apiDashboardToLocal(apiDashboard: ApiDashboard): ProjectDashboard {
  const content = apiDashboard.content as DashboardContent;

  // Extract panels from elements (cast to local types)
  const panels: Panel[] = [];
  const apiElements = content.elements ?? [];

  for (const el of apiElements) {
    if (el.type === 'panel' && el.data) {
      panels.push(el.data as unknown as Panel);
    }
  }

  // Convert elements to local format
  const elements: DashboardElement[] = apiElements.map((el) => {
    if (el.type === 'panel' && el.data) {
      return {
        type: 'panel' as const,
        id: el.id,
        data: el.data as unknown as Panel,
      };
    }
    // Row element - include gridPos (Grafana-style)
    const rowGridPos = (el as { gridPos?: { x: number; y: number; w: number; h: number } }).gridPos;
    return {
      type: 'row' as const,
      id: el.id,
      title: el.title ?? '',
      collapsed: el.collapsed ?? false,
      panels: (el as { panels?: PanelElement[] }).panels,
      gridPos: rowGridPos ?? { x: 0, y: 0, w: 24, h: 1 },
    };
  });

  return {
    id: apiDashboard.id,
    projectId: apiDashboard.project_id ?? '',
    title: apiDashboard.title,
    description: apiDashboard.description ?? undefined,
    tags: apiDashboard.tags ?? undefined,
    time: {
      preset: (content.time?.preset ?? '1h') as TimeRangePreset,
      from: content.time?.from ?? undefined,
      to: content.time?.to ?? undefined,
      refreshInterval: content.time?.refreshInterval ?? 30,
    },
    panels,
    elements,
    variables: content.variables as unknown as import('@/types/dashboard').DashboardVariable[] | undefined,
    version: apiDashboard.version,
    createdAt: apiDashboard.created_at,
    updatedAt: apiDashboard.updated_at,
  };
}

// Convert local dashboard to API content format (new Grafana-style format)
function dashboardToApiContent(dashboard: Dashboard | ProjectDashboard): DashboardContent {
  const projectDashboard = dashboard as ProjectDashboard;

  return {
    time: {
      preset: dashboard.time.preset,
      from: dashboard.time.from ?? null,
      to: dashboard.time.to ?? null,
      refreshInterval: dashboard.time.refreshInterval,
    },
    // Cast to API types (minor type differences are acceptable)
    elements: (projectDashboard.elements || []) as unknown as DashboardContent['elements'],
    variables: (projectDashboard.variables ?? []) as unknown as DashboardContent['variables'],
  };
}

// ==================== Store ====================

export const useDashboardStore = create<DashboardState>()((set, get) => ({
  // Initial state
  projects: [],
  dashboards: [],
  currentDashboardId: null,
  currentProjectId: null,
  isEditing: false,
  isLoading: false,
  error: null,
  lastFetchedDashboardId: null,

  // Reset all state to initial values
  reset: () => {
    set({
      projects: [],
      dashboards: [],
      currentDashboardId: null,
      currentProjectId: null,
      isEditing: false,
      isLoading: false,
      error: null,
      lastFetchedDashboardId: null,
    });
  },

  // Computed
  getCurrentDashboard: () => {
    const state = get();
    if (!state.currentDashboardId) return null;
    return findDashboard(state, state.currentDashboardId) ?? null;
  },

  getCurrentProject: () => {
    const state = get();
    if (!state.currentProjectId) return null;
    return findProject(state, state.currentProjectId) ?? null;
  },

  getDashboardsByProject: (projectId: string) => {
    const state = get();
    return state.dashboards.filter(
      (d): d is ProjectDashboard => isProjectDashboard(d) && d.projectId === projectId
    );
  },

  // API sync
  fetchProjects: async () => {
    set({ isLoading: true, error: null });
    try {
      const apiProjects = await dashboardProjectsApi.list();
      const projects = apiProjects.map(apiProjectToLocal);
      set({ projects, isLoading: false });
    } catch (error) {
      set({ error: (error as Error).message, isLoading: false });
    }
  },

  fetchDashboards: async (projectId?: string) => {
    set({ isLoading: true, error: null });
    try {
      const apiDashboards = await dashboardsApi.list(projectId ? { project_id: projectId } : undefined);
      // Fetch full content for each dashboard
      const dashboards = await Promise.all(
        apiDashboards.map(async (summary) => {
          const full = await dashboardsApi.get(summary.id);
          return apiDashboardToLocal(full);
        })
      );
      set((state) => {
        // Merge with existing dashboards (update or add)
        const existingIds = new Set(dashboards.map((d) => d.id));
        const filtered = state.dashboards.filter((d) => !existingIds.has(d.id));
        return { dashboards: [...filtered, ...dashboards], isLoading: false };
      });
    } catch (error) {
      set({ error: (error as Error).message, isLoading: false });
    }
  },

  fetchDashboard: async (id: string) => {
    set({ isLoading: true, error: null });
    try {
      const apiDashboard = await dashboardsApi.get(id);
      const dashboard = apiDashboardToLocal(apiDashboard);

      set((state) => ({
        dashboards: updateDashboardInList(state.dashboards, id, () => dashboard),
        isLoading: false,
        lastFetchedDashboardId: id, // Track this fetch
      }));
      return dashboard;
    } catch (error) {
      toast.error(i18n.t('dashboard.store.loadFailed'));
      set({ error: (error as Error).message, isLoading: false });
      return null;
    }
  },

  // Project CRUD
  createProject: async (name: string, description?: string) => {
    set({ isLoading: true, error: null });
    try {
      const apiProject = await dashboardProjectsApi.create({ name, description });
      const project = apiProjectToLocal(apiProject);
      set((state) => ({
        projects: [...state.projects, project],
        currentProjectId: project.id,
        isLoading: false,
      }));
      return project;
    } catch (error) {
      set({ error: (error as Error).message, isLoading: false });
      // Fallback to local creation
      const project = createProject(name, description);
      set((state) => ({
        projects: [...state.projects, project],
        currentProjectId: project.id,
      }));
      return project;
    }
  },

  updateProject: async (id: string, updates: Partial<Project>) => {
    // Optimistic update
    set((state) => ({
      projects: updateProjectInList(state.projects, id, (p) => ({
        ...p,
        ...updates,
        updatedAt: new Date().toISOString(),
      })),
    }));
    try {
      await dashboardProjectsApi.update(id, {
        name: updates.name,
        description: updates.description,
      });
    } catch (error) {
      toast.error(i18n.t('dashboard.store.updateProjectFailed'));
    }
  },

  deleteProject: async (id: string) => {
    set({ isLoading: true, error: null });
    try {
      await dashboardProjectsApi.delete(id);
      set((state) => ({
        projects: state.projects.filter((p) => p.id !== id),
        dashboards: state.dashboards.filter(
          (d) => !isProjectDashboard(d) || d.projectId !== id
        ),
        currentProjectId: state.currentProjectId === id ? null : state.currentProjectId,
        isLoading: false,
      }));
    } catch (error) {
      set({ error: (error as Error).message, isLoading: false });
    }
  },

  setCurrentProject: (id: string | null) => {
    set({ currentProjectId: id });
  },

  // Dashboard CRUD
  createDashboard: (title: string) => {
    const dashboard = createDashboard(title);
    set((state) => ({
      dashboards: [...state.dashboards, dashboard],
      currentDashboardId: dashboard.id,
    }));
    return dashboard;
  },

  createDashboardInProject: async (projectId: string, title: string) => {
    set({ isLoading: true, error: null });
    try {
      const content: DashboardContent = {
        time: { preset: '1h', refreshInterval: 30, from: null, to: null },
        elements: [], // New Grafana-style format
        variables: [],
      };
      const apiDashboard = await dashboardsApi.create({
        project_id: projectId,
        title,
        content,
      });
      const dashboard = apiDashboardToLocal(apiDashboard);
      set((state) => ({
        dashboards: [...state.dashboards, dashboard],
        currentDashboardId: dashboard.id,
        isLoading: false,
      }));
      return dashboard;
    } catch (error) {
      set({ error: (error as Error).message, isLoading: false });
      // Fallback to local creation
      const dashboard = createProjectDashboard(projectId, title);
      set((state) => ({
        dashboards: [...state.dashboards, dashboard],
        currentDashboardId: dashboard.id,
      }));
      return dashboard;
    }
  },

  updateDashboard: (id: string, updates: Partial<Dashboard>) => {
    set((state) => ({
      dashboards: updateDashboardInList(state.dashboards, id, (d) => ({
        ...d,
        ...updates,
        updatedAt: new Date().toISOString(),
        // Don't increment version locally - let server control it
      })),
    }));
  },

  saveDashboard: async (id: string) => {
    const state = get();
    const dashboard = findDashboard(state, id);
    if (!dashboard) return;

    try {
      const content = dashboardToApiContent(dashboard);

      const updatedDashboard = await dashboardsApi.update(id, {
        title: dashboard.title,
        content,
      });

      // Update store with the dashboard from server (including new version)
      const localDashboard = apiDashboardToLocal(updatedDashboard);

      set((state) => ({
        dashboards: updateDashboardInList(state.dashboards, id, () => localDashboard),
      }));

      return localDashboard;
    } catch (error) {
      toast.error(i18n.t('dashboard.store.saveFailed'));
      throw error;
    }
  },

  deleteDashboard: async (id: string) => {
    set({ isLoading: true, error: null });
    try {
      await dashboardsApi.delete(id);
      set((state) => ({
        dashboards: state.dashboards.filter((d) => d.id !== id),
        currentDashboardId: state.currentDashboardId === id ? null : state.currentDashboardId,
        isLoading: false,
      }));
    } catch (error) {
      set({ error: (error as Error).message, isLoading: false });
    }
  },

  duplicateDashboard: async (id: string) => {
    const state = get();
    const original = findDashboard(state, id);
    if (!original) return null;

    set({ isLoading: true, error: null });
    try {
      const apiDashboard = await dashboardsApi.duplicate(id, {
        new_title: `${original.title} (Copy)`,
      });
      const dashboard = apiDashboardToLocal(apiDashboard);
      set((state) => ({
        dashboards: [...state.dashboards, dashboard],
        isLoading: false,
      }));
      return dashboard;
    } catch (error) {
      set({ error: (error as Error).message, isLoading: false });
      // Fallback to local duplication
      const now = new Date().toISOString();

      let newDashboard: Dashboard | ProjectDashboard;
      if (isProjectDashboard(original)) {
        // For ProjectDashboard, duplicate elements
        newDashboard = {
          ...original,
          id: `dashboard-${Date.now()}-${Math.random().toString(36).slice(2, 9)}`,
          title: `${original.title} (Copy)`,
          version: 1,
          createdAt: now,
          updatedAt: now,
          elements: original.elements.map((el) => {
            if (el.type === 'row') {
              return { ...el, id: `row-${Date.now()}-${Math.random().toString(36).slice(2, 9)}` };
            } else {
              return {
                ...el,
                id: `panel-${Date.now()}-${Math.random().toString(36).slice(2, 9)}`,
                data: {
                  ...el.data,
                  id: `panel-${Date.now()}-${Math.random().toString(36).slice(2, 9)}`,
                },
              };
            }
          }),
        };
      } else {
        // For regular Dashboard (should not happen), just copy
        newDashboard = {
          ...original,
          id: `dashboard-${Date.now()}-${Math.random().toString(36).slice(2, 9)}`,
          title: `${original.title} (Copy)`,
          version: 1,
          createdAt: now,
          updatedAt: now,
        };
      }

      set((state) => ({
        dashboards: [...state.dashboards, newDashboard],
      }));
      return newDashboard;
    }
  },

  moveDashboardToProject: (dashboardId: string, projectId: string) => {
    set((state) => ({
      dashboards: updateDashboardInList(state.dashboards, dashboardId, (d) => {
        if (isProjectDashboard(d)) {
          return { ...d, projectId, updatedAt: new Date().toISOString() };
        }
        // Convert regular dashboard to project dashboard
        return {
          ...d,
          projectId,
          elements: [],
          updatedAt: new Date().toISOString(),
        } as ProjectDashboard;
      }),
    }));
    // Sync to backend
    const state = get();
    const dashboard = findDashboard(state, dashboardId);
    if (dashboard) {
      dashboardsApi.update(dashboardId, { project_id: projectId }).catch(() => toast.error(i18n.t('dashboard.store.syncFailed')));
    }
  },

  setCurrentDashboard: (id: string | null) => {
    set({ currentDashboardId: id });
  },

  // Clone Built-in Dashboard
  cloneBuiltInDashboard: async (builtInType: BuiltInDashboardType, projectId: string) => {
    const now = new Date().toISOString();
    const titleMap: Record<BuiltInDashboardType, string> = {
      overview: 'Overview',
      routes: 'Routes',
      keys: 'API Keys',
      providers: 'Providers',
      errors: 'Errors',
      costs: 'Costs',
      traffic: 'Traffic',
      performance: 'Performance',
      security: 'Security',
      reliability: 'Reliability',
      'end-users': 'End Users',
    };

    // Check if this is one of the new built-in dashboard types with panel definitions
    const newBuiltInTypes: BuiltInDashboardId[] = ['overview', 'traffic', 'performance', 'costs', 'security', 'reliability', 'end-users'];
    const isNewBuiltInType = newBuiltInTypes.includes(builtInType as BuiltInDashboardId);

    // Clone panels from built-in dashboard if available
    let clonedPanels: Panel[] = [];
    let clonedElements: DashboardElement[] = [];

    if (isNewBuiltInType) {
      const builtInId = builtInType as BuiltInDashboardId;
      clonedPanels = cloneBuiltInDashboardPanels(builtInId);

      // Convert panels to PanelElements for the elements array
      clonedElements = clonedPanels.map((panel): PanelElement => ({
        type: 'panel',
        id: panel.id,
        data: panel,
      }));
    }

    // Add timestamp to make title unique
    const timestamp = new Date().toLocaleString('en-US', {
      month: 'short',
      day: 'numeric',
      hour: '2-digit',
      minute: '2-digit',
    });
    const title = `${titleMap[builtInType]} (Cloned ${timestamp})`;
    const description = `Cloned from built-in ${titleMap[builtInType]} dashboard`;
    const tags = ['cloned', builtInType];

    // Create dashboard via API first to get the correct ID
    try {
      set({ isLoading: true, error: null });

      const content = dashboardToApiContent({
        id: '', // Will be assigned by backend
        projectId,
        title,
        description,
        tags,
        time: { preset: '1h', refreshInterval: 30 },
        panels: clonedPanels,
        elements: clonedElements,
        version: 1,
        createdAt: now,
        updatedAt: now,
      });

      const apiDashboard = await dashboardsApi.create({
        project_id: projectId,
        title,
        description,
        tags,
        content,
      });

      // Convert API response to local format
      const dashboard = apiDashboardToLocal(apiDashboard);

      set((state) => ({
        dashboards: [...state.dashboards, dashboard],
        isLoading: false,
      }));

      return dashboard;
    } catch (error) {
      toast.error(i18n.t('dashboard.store.cloneFailed'));
      set({ error: (error as Error).message, isLoading: false });
      // Return null on failure - don't create local-only dashboard
      return null;
    }
  },

  // Panel CRUD
  addPanel: (dashboardId: string, type: PanelType, title: string, panelData?: Partial<Panel>) => {
    const state = get();
    const dashboard = findDashboard(state, dashboardId);
    if (!dashboard) return null;

    const position = getNextPanelPosition(dashboard);
    const basePanel = createPanel(type, title, position);

    const panel: Panel = panelData
      ? {
          ...basePanel,
          ...panelData,
          id: panelData.id ?? basePanel.id,
          type: panelData.type ?? type,
          title: panelData.title ?? title,
          gridPos: panelData.gridPos ? {
            x: panelData.gridPos.x ?? position.x,
            y: panelData.gridPos.y ?? position.y,
            w: panelData.gridPos.w ?? position.w,
            h: panelData.gridPos.h ?? position.h,
          } : position,
        }
      : basePanel;

    set((state) => ({
      dashboards: updateDashboardInList(state.dashboards, dashboardId, (d) => {
        // For ProjectDashboard with elements array, also add to elements
        if (isProjectDashboard(d) && d.elements !== undefined) {
          const panelElement: PanelElement = {
            type: 'panel',
            id: panel.id,
            data: panel,
          };

          // Grafana-style: Move all existing elements down by panel height
          const panelHeight = panel.gridPos.h;
          const movedElements = moveElementsDown(d.elements, panelHeight);

          // Add new panel element
          const newElements = [...movedElements, panelElement];
          const sortedElements = sortElementsByGridPos(newElements);

          // Also move existing panels down
          const movedPanels = d.panels.map((p) => ({
            ...p,
            gridPos: { ...p.gridPos, y: p.gridPos.y + panelHeight },
          }));

          return {
            ...d,
            panels: [...movedPanels, panel],
            elements: sortedElements,
            updatedAt: new Date().toISOString(),
          };
        }

        return {
          ...d,
          panels: [...d.panels, panel],
          updatedAt: new Date().toISOString(),
        };
      }),
      // Update lastFetchedDashboardId to prevent refetch
      lastFetchedDashboardId: dashboardId,
    }));

    return panel;
  },

  updatePanel: (dashboardId: string, panelId: string, updates: Partial<Panel>) => {
    set((state) => ({
      dashboards: updateDashboardInList(state.dashboards, dashboardId, (d) => {
        const updatedPanels = d.panels.map((p) => (p.id === panelId ? { ...p, ...updates } : p));

        // For ProjectDashboard with elements array, also update in elements
        if (isProjectDashboard(d) && d.elements !== undefined) {
          const updatedElements = d.elements.map((el) => {
            if (el.type === 'panel' && el.id === panelId) {
              return {
                ...el,
                data: { ...el.data, ...updates },
              };
            }
            return el;
          });
          return {
            ...d,
            panels: updatedPanels,
            elements: updatedElements,
            updatedAt: new Date().toISOString(),
          };
        }

        return {
          ...d,
          panels: updatedPanels,
          updatedAt: new Date().toISOString(),
        };
      }),
    }));
  },

  deletePanel: (dashboardId: string, panelId: string) => {
    set((state) => ({
      dashboards: updateDashboardInList(state.dashboards, dashboardId, (d) => {
        const updatedPanels = d.panels.filter((p) => p.id !== panelId);

        // For ProjectDashboard with elements array, also delete from elements
        if (isProjectDashboard(d) && d.elements !== undefined) {
          return {
            ...d,
            panels: updatedPanels,
            elements: d.elements.filter((el) => el.type !== 'panel' || el.id !== panelId),
            updatedAt: new Date().toISOString(),
          };
        }

        return {
          ...d,
          panels: updatedPanels,
          updatedAt: new Date().toISOString(),
        };
      }),
    }));
  },

  duplicatePanel: (dashboardId: string, panelId: string) => {
    const state = get();
    const dashboard = findDashboard(state, dashboardId);
    if (!dashboard) return null;

    const original = findPanel(dashboard, panelId);
    if (!original) return null;

    const position = getNextPanelPosition(dashboard);
    const newPanel: Panel = {
      ...original,
      id: `panel-${Date.now()}-${Math.random().toString(36).slice(2, 9)}`,
      title: `${original.title} (Copy)`,
      gridPos: {
        ...original.gridPos,
        ...position,
      },
    };

    set((state) => ({
      dashboards: updateDashboardInList(state.dashboards, dashboardId, (d) => {
        // For ProjectDashboard with elements array, also add to elements
        if (isProjectDashboard(d) && d.elements !== undefined) {
          const panelElement: PanelElement = {
            type: 'panel',
            id: newPanel.id,
            data: newPanel,
          };

          // Grafana-style: Move all existing elements down by panel height
          const panelHeight = newPanel.gridPos.h;
          const movedElements = moveElementsDown(d.elements, panelHeight);

          // Add new panel element
          const newElements = [...movedElements, panelElement];
          const sortedElements = sortElementsByGridPos(newElements);

          // Also move existing panels down
          const movedPanels = d.panels.map((p) => ({
            ...p,
            gridPos: { ...p.gridPos, y: p.gridPos.y + panelHeight },
          }));

          return {
            ...d,
            panels: [...movedPanels, newPanel],
            elements: sortedElements,
            updatedAt: new Date().toISOString(),
          };
        }
        // Legacy format: only update panels
        return {
          ...d,
          panels: [...d.panels, newPanel],
          updatedAt: new Date().toISOString(),
        };
      }),
    }));

    return newPanel;
  },

  movePanel: (dashboardId: string, panelId: string, gridPos: Panel['gridPos']) => {
    set((state) => ({
      dashboards: updateDashboardInList(state.dashboards, dashboardId, (d) => {
        const updatedPanels = d.panels.map((p) => (p.id === panelId ? { ...p, gridPos } : p));

        // For ProjectDashboard with elements array, also update in elements
        if (isProjectDashboard(d) && d.elements !== undefined) {
          const updatedElements = d.elements.map((el) => {
            if (el.type === 'panel' && el.id === panelId) {
              return {
                ...el,
                data: { ...el.data, gridPos },
              };
            }
            return el;
          });
          return {
            ...d,
            panels: updatedPanels,
            elements: updatedElements,
            updatedAt: new Date().toISOString(),
          };
        }
        // Legacy format: only update panels
        return {
          ...d,
          panels: updatedPanels,
          updatedAt: new Date().toISOString(),
        };
      }),
    }));
  },

  swapPanelPositions: (dashboardId: string, panelId1: string, panelId2: string) => {
    set((state) => ({
      dashboards: updateDashboardInList(state.dashboards, dashboardId, (d) => {
        const panel1 = d.panels.find((p) => p.id === panelId1);
        const panel2 = d.panels.find((p) => p.id === panelId2);
        if (!panel1 || !panel2) return d;

        // Swap gridPos
        const temp = { ...panel1.gridPos };
        const updatedPanels = d.panels.map((p) => {
          if (p.id === panelId1) {
            return { ...p, gridPos: { ...panel2.gridPos } };
          }
          if (p.id === panelId2) {
            return { ...p, gridPos: { ...temp } };
          }
          return p;
        });

        // For ProjectDashboard with elements array, also update in elements
        if (isProjectDashboard(d) && d.elements !== undefined) {
          const updatedElements = d.elements.map((el) => {
            if (el.type === 'panel') {
              if (el.id === panelId1) {
                return {
                  ...el,
                  data: { ...el.data, gridPos: { ...panel2.gridPos } },
                };
              }
              if (el.id === panelId2) {
                return {
                  ...el,
                  data: { ...el.data, gridPos: { ...temp } },
                };
              }
            }
            return el;
          });
          return {
            ...d,
            panels: updatedPanels,
            elements: updatedElements,
            updatedAt: new Date().toISOString(),
          };
        }

        return {
          ...d,
          panels: updatedPanels,
          updatedAt: new Date().toISOString(),
        };
      }),
    }));
  },

  getPanel: (dashboardId: string, panelId: string) => {
    const state = get();
    const dashboard = findDashboard(state, dashboardId);
    if (!dashboard) return undefined;
    return findPanel(dashboard, panelId);
  },

  // Panel Query CRUD
  addQuery: (dashboardId: string, panelId: string, query: PanelQuery) => {
    set((state) => ({
      dashboards: updateDashboardInList(state.dashboards, dashboardId, (d) => ({
        ...d,
        panels: d.panels.map((p) =>
          p.id === panelId ? { ...p, queries: [...(p.queries ?? []), query] } : p
        ),
        updatedAt: new Date().toISOString(),
      })),
    }));
  },

  updateQuery: (
    dashboardId: string,
    panelId: string,
    queryId: string,
    updates: Partial<PanelQuery>
  ) => {
    set((state) => ({
      dashboards: updateDashboardInList(state.dashboards, dashboardId, (d) => ({
        ...d,
        panels: d.panels.map((p) =>
          p.id === panelId
            ? {
                ...p,
                queries: p.queries?.map((q) => (q.id === queryId ? { ...q, ...updates } : q)),
              }
            : p
        ),
        updatedAt: new Date().toISOString(),
      })),
    }));
  },

  deleteQuery: (dashboardId: string, panelId: string, queryId: string) => {
    set((state) => ({
      dashboards: updateDashboardInList(state.dashboards, dashboardId, (d) => ({
        ...d,
        panels: d.panels.map((p) =>
          p.id === panelId
            ? {
                ...p,
                queries: p.queries?.filter((q) => q.id !== queryId),
              }
            : p
        ),
        updatedAt: new Date().toISOString(),
      })),
    }));
  },

  // Time settings
  setTimeSettings: (dashboardId: string, settings: Partial<DashboardTimeSettings>) => {
    set((state) => ({
      dashboards: updateDashboardInList(state.dashboards, dashboardId, (d) => ({
        ...d,
        time: { ...d.time, ...settings },
        updatedAt: new Date().toISOString(),
      })),
    }));
  },

  setTimePreset: (dashboardId: string, preset: TimeRangePreset) => {
    set((state) => ({
      dashboards: updateDashboardInList(state.dashboards, dashboardId, (d) => ({
        ...d,
        time: { ...d.time, preset },
        updatedAt: new Date().toISOString(),
      })),
    }));
  },

  setRefreshInterval: (dashboardId: string, interval: number) => {
    set((state) => ({
      dashboards: updateDashboardInList(state.dashboards, dashboardId, (d) => ({
        ...d,
        time: { ...d.time, refreshInterval: interval },
        updatedAt: new Date().toISOString(),
      })),
    }));
  },

  // Edit mode
  setEditing: (editing: boolean) => {
    set({ isEditing: editing });
  },

  // Import/Export (Native format)
  exportDashboard: (id: string) => {
    const state = get();
    const dashboard = findDashboard(state, id);
    if (!dashboard) return null;

    return JSON.stringify(dashboard, null, 2);
  },

  importDashboard: (json: string) => {
    try {
      const data = JSON.parse(json) as Dashboard;

      const now = new Date().toISOString();
      const newDashboard: Dashboard = {
        ...data,
        id: `dashboard-${Date.now()}-${Math.random().toString(36).slice(2, 9)}`,
        title: data.title.includes('(Imported)') ? data.title : `${data.title} (Imported)`,
        version: 1,
        createdAt: now,
        updatedAt: now,
        panels: data.panels.map((p) => ({
          ...p,
          id: `panel-${Date.now()}-${Math.random().toString(36).slice(2, 9)}`,
        })),
      };

      set((state) => ({
        dashboards: [...state.dashboards, newDashboard],
      }));

      return newDashboard;
    } catch {
      toast.error(i18n.t('dashboard.store.importFailed'));
      return null;
    }
  },

  // ==================== New Element-based CRUD (Grafana-style unified array) ====================

  /**
   * Add a new element (row or panel) to the dashboard
   *
   * Grafana-style: Move all existing elements down, then add new element at y=0.
   * This matches Grafana's calculateNewPanelGridPos() behavior.
   */
  addElement: (dashboardId: string, element: DashboardElement, _index?: number) => {
    set((state) => ({
      dashboards: updateDashboardInList(state.dashboards, dashboardId, (d) => {
        if (!isProjectDashboard(d)) return d;

        // Grafana-style: Calculate how much to move existing elements down
        const elementHeight = element.type === 'row'
          ? (element.gridPos?.h ?? 1)
          : element.data.gridPos.h;

        // Move all existing elements down by the new element's height
        const movedElements = moveElementsDown(d.elements || [], elementHeight);

        // Add new element (at y=0 as set in getNextPanelPosition/addRowElement)
        const newElements = [...movedElements, element];

        // Grafana-style: Sort by gridPos after adding
        const sortedElements = sortElementsByGridPos(newElements);

        // Also update panels array for backward compatibility
        let panels = d.panels;
        if (element.type === 'panel') {
          // Move existing panels down
          panels = d.panels.map((p) => ({
            ...p,
            gridPos: { ...p.gridPos, y: p.gridPos.y + elementHeight },
          }));
          // Add new panel
          panels = [...panels, element.data];
        } else {
          // Just move existing panels down for row
          panels = d.panels.map((p) => ({
            ...p,
            gridPos: { ...p.gridPos, y: p.gridPos.y + elementHeight },
          }));
        }

        return {
          ...d,
          elements: sortedElements,
          panels,
          updatedAt: new Date().toISOString(),
        };
      }),
      // CRITICAL: Update lastFetchedDashboardId to prevent refetch
      lastFetchedDashboardId: dashboardId,
    }));
  },

  /**
   * Delete an element (row or panel) by ID
   *
   * Grafana-style: When deleting a collapsed row, also delete the panels stored in row.panels
   */
  deleteElement: (dashboardId: string, elementId: string) => {
    set((state) => ({
      dashboards: updateDashboardInList(state.dashboards, dashboardId, (d) => {
        if (!isProjectDashboard(d)) return d;

        // Find the element to delete
        const elementToDelete = (d.elements || []).find((el) => el.id === elementId);

        // Collect panel IDs to delete (including those stored in collapsed row.panels)
        const panelIdsToDelete = new Set<string>();
        if (elementToDelete) {
          if (elementToDelete.type === 'panel') {
            panelIdsToDelete.add(elementToDelete.id);
          } else if (elementToDelete.type === 'row' && elementToDelete.panels) {
            // Grafana-style: collapsed row stores panels in row.panels
            for (const pe of elementToDelete.panels) {
              panelIdsToDelete.add(pe.id);
            }
          }
        }

        const elements = (d.elements || []).filter((el) => el.id !== elementId);
        const panels = d.panels.filter((p) => !panelIdsToDelete.has(p.id));

        return {
          ...d,
          elements,
          panels,
          updatedAt: new Date().toISOString(),
        };
      }),
      lastFetchedDashboardId: dashboardId,
    }));
  },

  /**
   * Move an element from one index to another
   */
  moveElement: (dashboardId: string, fromIndex: number, toIndex: number) => {
    set((state) => ({
      dashboards: updateDashboardInList(state.dashboards, dashboardId, (d) => {
        if (!isProjectDashboard(d)) return d;
        const elements = [...(d.elements || [])];
        const [movedElement] = elements.splice(fromIndex, 1);
        elements.splice(toIndex, 0, movedElement);
        return {
          ...d,
          elements,
          updatedAt: new Date().toISOString(),
        };
      }),
      // Update lastFetchedDashboardId to prevent refetch
      lastFetchedDashboardId: dashboardId,
    }));
  },

  /**
   * Update a row element's properties
   */
  updateRowElement: (dashboardId: string, rowId: string, updates: Partial<Omit<RowElement, 'type' | 'id'>>) => {
    set((state) => ({
      dashboards: updateDashboardInList(state.dashboards, dashboardId, (d) => {
        if (!isProjectDashboard(d)) return d;

        const elements = (d.elements || []).map((el) => {
          if (el.type === 'row' && el.id === rowId) {
            return { ...el, ...updates };
          }
          return el;
        });

        return {
          ...d,
          elements,
          updatedAt: new Date().toISOString(),
        };
      }),
      lastFetchedDashboardId: dashboardId,
    }));
  },

  /**
   * Update a panel element's data
   */
  updatePanelElement: (dashboardId: string, panelId: string, updates: Partial<Panel>) => {
    set((state) => ({
      dashboards: updateDashboardInList(state.dashboards, dashboardId, (d) => {
        if (!isProjectDashboard(d)) return d;

        // Update in elements array
        const elements = (d.elements || []).map((el) => {
          if (el.type === 'panel' && el.id === panelId) {
            return {
              ...el,
              data: { ...el.data, ...updates },
            };
          }
          return el;
        });

        // Also update in panels array
        const panels = d.panels.map((p) => (p.id === panelId ? { ...p, ...updates } : p));

        return {
          ...d,
          elements,
          panels,
          updatedAt: new Date().toISOString(),
        };
      }),
      // Update lastFetchedDashboardId to prevent refetch
      lastFetchedDashboardId: dashboardId,
    }));
  },

  /**
   * Grafana-style row toggle:
   * - When collapsing: store panels inside row.panels, remove from main array
   * - When expanding: restore panels from row.panels to main array after the row
   *
   * This ensures panels move with their parent row when dragged.
   * Also keeps d.panels (legacy array) in sync with d.elements.
   *
   * Matches Grafana's DashboardModel.toggleRow() exactly.
   */
  toggleRowElement: (dashboardId: string, rowId: string) => {
    set((state) => ({
      dashboards: updateDashboardInList(state.dashboards, dashboardId, (d) => {
        if (!isProjectDashboard(d)) return d;

        // First, sort elements by gridPos to ensure correct row-panel relationships
        const sortedElements = sortElementsByGridPos(d.elements || []);

        // Find the row
        const rowIndex = sortedElements.findIndex((el) => el.type === 'row' && el.id === rowId);
        if (rowIndex === -1) return d;

        const row = sortedElements[rowIndex] as RowElement;

        if (!row.collapsed) {
          // COLLAPSING: Get panels belonging to this row, remove from array, store in row.panels
          const rowPanels = getRowPanels(sortedElements, rowIndex);

          // Remove panels from elements array
          const rowPanelIds = new Set(rowPanels.map((p) => p.id));
          const newElements = sortedElements.filter((el) => !rowPanelIds.has(el.id));

          // Update the row with collapsed=true and panels stored inside
          const updatedElements = newElements.map((el) => {
            if (el.type === 'row' && el.id === rowId) {
              return {
                ...el,
                collapsed: true,
                panels: rowPanels,  // Store panels inside row
              };
            }
            return el;
          });

          // Also update panels array (remove the panels we stored in row.panels)
          const panels = d.panels.filter((p) => !rowPanelIds.has(p.id));

          return {
            ...d,
            elements: updatedElements,
            panels,
            updatedAt: new Date().toISOString(),
          };
        } else {
          // EXPANDING: Restore panels from row.panels to main array after the row
          // Grafana's toggleRow logic (lines 1038-1100)
          const rowPanels = row.panels || [];

          if (rowPanels.length === 0) {
            // No panels to restore, just toggle collapsed flag
            const updatedElements = sortedElements.map((el) => {
              if (el.type === 'row' && el.id === rowId) {
                return { ...el, collapsed: false, panels: [] };
              }
              return el;
            });
            return {
              ...d,
              elements: updatedElements,
              updatedAt: new Date().toISOString(),
            };
          }

          // Grafana: Calculate Y position adjustment
          // Use first panel to figure out if it was moved or pushed
          const rowY = row.gridPos?.y ?? 0;
          const rowH = row.gridPos?.h ?? 1;
          const firstPanelYPos = rowPanels[0]?.data?.gridPos?.y ?? rowY;
          const yDiff = firstPanelYPos - (rowY + rowH);

          // Grafana: y max will represent the bottom y pos after all panels have been added
          // needed to know how much panels below should be pushed down
          let yMax = rowY;

          // Adjust panel Y positions and calculate yMax
          const adjustedRowPanels: PanelElement[] = [];
          for (const panelEl of rowPanels) {
            // set the y gridPos if it wasn't already set
            const panelY = panelEl.data.gridPos.y ?? rowY;
            // make sure y is adjusted (in case row moved while collapsed)
            const newY = panelY - yDiff;

            const adjustedPanel: PanelElement = {
              ...panelEl,
              data: {
                ...panelEl.data,
                gridPos: {
                  ...panelEl.data.gridPos,
                  y: newY,
                },
              },
            };
            adjustedRowPanels.push(adjustedPanel);

            // update y max
            yMax = Math.max(yMax, newY + panelEl.data.gridPos.h);
          }

          // Grafana: calculate pushDownAmount (ensure non-negative)
          const pushDownAmount = Math.max(0, yMax - rowY - 1);

          // Build new elements array
          const beforeRow = sortedElements.slice(0, rowIndex);
          const updatedRow: RowElement = {
            ...row,
            collapsed: false,
            panels: [],  // Clear panels from row after expanding
          };
          const afterRow = sortedElements.slice(rowIndex + 1);

          // Grafana: push panels below down
          const pushedDownAfterRow = afterRow.map((el) => {
            if (el.type === 'panel') {
              return {
                ...el,
                data: {
                  ...el.data,
                  gridPos: {
                    ...el.data.gridPos,
                    y: el.data.gridPos.y + pushDownAmount,
                  },
                },
              };
            } else if (el.type === 'row') {
              return {
                ...el,
                gridPos: {
                  ...el.gridPos,
                  y: (el.gridPos?.y ?? 0) + pushDownAmount,
                },
              };
            }
            return el;
          });

          // Insert panels between row and rest
          const newElements = [...beforeRow, updatedRow, ...adjustedRowPanels, ...pushedDownAfterRow];

          // Sort by gridPos
          const sortedNewElements = sortElementsByGridPos(newElements);

          // Also update panels array (avoid duplicates)
          const existingPanelIds = new Set(d.panels.map((p) => p.id));
          const newPanelsToAdd = adjustedRowPanels
            .filter((pe) => !existingPanelIds.has(pe.id))
            .map((pe) => pe.data);
          const panels = [...d.panels, ...newPanelsToAdd];

          return {
            ...d,
            elements: sortedNewElements,
            panels,
            updatedAt: new Date().toISOString(),
          };
        }
      }),
      lastFetchedDashboardId: dashboardId,
    }));
  },

  /**
   * Get element index by ID
   */
  getElementIndex: (dashboardId: string, elementId: string): number => {
    const state = get();
    const dashboard = findDashboard(state, dashboardId);
    if (!dashboard || !isProjectDashboard(dashboard)) return -1;
    if (!dashboard.elements) return -1;
    return dashboard.elements.findIndex((el) => {
      if (el.type === 'row') return el.id === elementId;
      if (el.type === 'panel') return el.id === elementId;
      return false;
    });
  },

  /**
   * Add a new panel element (wraps Panel in PanelElement)
   */
  addPanelElement: (dashboardId: string, panel: Panel, index?: number) => {
    const state = get();
    const dashboard = findDashboard(state, dashboardId);
    if (!dashboard) return;

    // If gridPos is undefined, calculate next position
    const finalPanel = panel.gridPos
      ? panel
      : {
          ...panel,
          gridPos: getNextPanelPosition(dashboard),
        };

    const panelElement: PanelElement = {
      type: 'panel',
      id: finalPanel.id,
      data: finalPanel,
    };
    get().addElement(dashboardId, panelElement, index);
  },

  /**
   * Add a new row element
   *
   * Grafana-style: New row starts at y=0, then sortElementsByGridPos
   * positions it correctly. react-grid-layout will push existing elements down.
   */
  addRowElement: (dashboardId: string, title: string, _index?: number) => {
    // Grafana-style: New row at top (y=0)
    // sortElementsByGridPos in addElement will position it correctly
    const rowElement: RowElement = {
      type: 'row',
      id: `rw_${Date.now().toString(36)}${Math.random().toString(36).slice(2, 9)}`,
      title,
      collapsed: false,
      panels: [],
      gridPos: { x: 0, y: 0, w: 24, h: 1 }, // Top of dashboard
    };
    // addElement will add and sort by gridPos
    get().addElement(dashboardId, rowElement);
  },

  /**
   * Update element gridPos from layout changes
   *
   * Grafana-style: After updating positions, SORT elements by gridPos.
   * This matches Grafana's onLayoutChange which calls sortPanelsByGridPos().
   *
   * Row-panel relationships are determined by position (y coordinate),
   * not by array order. After sorting, panels between row N and row N+1
   * belong to row N.
   */
  updateLayoutPositions: (dashboardId: string, layout: Array<{ i: string; x: number; y: number; w: number; h: number }>) => {
    set((state) => ({
      dashboards: updateDashboardInList(state.dashboards, dashboardId, (d) => {
        if (!isProjectDashboard(d)) return d;

        // Create a map of layout positions by element id
        const layoutMap = new Map(layout.map(item => [item.i, item]));

        // Update gridPos for all elements
        const updatedElements = (d.elements || []).map((el) => {
          const layoutItem = layoutMap.get(el.id);
          if (!layoutItem) return el;

          if (el.type === 'panel') {
            return {
              ...el,
              data: {
                ...el.data,
                gridPos: {
                  x: layoutItem.x,
                  y: layoutItem.y,
                  w: layoutItem.w,
                  h: layoutItem.h,
                },
              },
            };
          }
          if (el.type === 'row') {
            return {
              ...el,
              gridPos: {
                x: layoutItem.x,
                y: layoutItem.y,
                w: layoutItem.w,
                h: layoutItem.h,
              },
            };
          }
          return el;
        });

        // Grafana-style: Sort elements by gridPos after layout change
        const sortedElements = sortElementsByGridPos(updatedElements);

        // Also update panels array
        const panels = d.panels.map((p) => {
          const layoutItem = layoutMap.get(p.id);
          if (!layoutItem) return p;
          return {
            ...p,
            gridPos: {
              x: layoutItem.x,
              y: layoutItem.y,
              w: layoutItem.w,
              h: layoutItem.h,
            },
          };
        });

        return {
          ...d,
          elements: sortedElements,
          panels,
          updatedAt: new Date().toISOString(),
        };
      }),
      lastFetchedDashboardId: dashboardId,
    }));
  },

  // Grafana-compatible Import/Export
  exportToGrafanaJson: (id: string) => {
    const state = get();
    const dashboard = findDashboard(state, id);
    if (!dashboard) return null;

    const projectDashboard: ProjectDashboard = isProjectDashboard(dashboard)
      ? dashboard
      : {
          ...dashboard,
          projectId: '',
          elements: [],
        };

    return exportToGrafana(projectDashboard);
  },

  importFromGrafanaJson: async (json: string, projectId: string) => {
    try {
      const data = JSON.parse(json);

      if (!validateGrafanaDashboard(data)) {
        toast.error(i18n.t('dashboard.store.invalidGrafanaFormat'));
        return null;
      }

      // First create locally
      const localDashboard = importFromGrafana(data as GrafanaDashboard, projectId);

      set((state) => ({
        dashboards: [...state.dashboards, localDashboard],
      }));

      // Then sync to backend
      try {
        const apiDashboard = await dashboardsApi.import({
          project_id: projectId,
          grafana_json: data as unknown as Record<string, unknown>,
        });
        // Update with the backend-generated ID
        set((state) => ({
          dashboards: state.dashboards.map((d) =>
            d.id === localDashboard.id ? apiDashboardToLocal(apiDashboard) : d
          ),
        }));
      } catch (error) {
        toast.error(i18n.t('dashboard.store.grafanaSyncFailed'));
      }

      return localDashboard;
    } catch (error) {
      toast.error(i18n.t('dashboard.store.grafanaImportFailed'));
      return null;
    }
  },

  // ==================== Compressed Import/Export ====================

  /**
   * Export dashboard as compressed base64 string (gzip)
   * Useful for sharing large dashboards or local backup
   */
  exportDashboardCompressed: async (id: string) => {
    const state = get();
    const dashboard = findDashboard(state, id);
    if (!dashboard) return null;

    try {
      const compressed = await compressDashboardContent(dashboard);
      return compressed;
    } catch (error) {
      toast.error(i18n.t('dashboard.store.compressFailed'));
      // Fallback to uncompressed JSON
      return JSON.stringify(dashboard);
    }
  },

  /**
   * Import dashboard from compressed or uncompressed data
   * Auto-detects format and decompresses if needed
   */
  importDashboardCompressed: async (data: string, projectId?: string) => {
    try {
      // Smart decompress handles both compressed and uncompressed data
      const dashboardData = await smartDecompress<Dashboard | ProjectDashboard>(data);

      const now = new Date().toISOString();
      let newDashboard: Dashboard | ProjectDashboard;

      if (projectId && isProjectDashboard(dashboardData)) {
        // Import as ProjectDashboard with new project
        newDashboard = {
          ...dashboardData,
          id: `db_${Date.now().toString(36)}${Math.random().toString(36).slice(2, 9)}`,
          projectId,
          title: dashboardData.title.includes('(Imported)') ? dashboardData.title : `${dashboardData.title} (Imported)`,
          version: 1,
          createdAt: now,
          updatedAt: now,
          // Regenerate panel IDs
          elements: (dashboardData.elements || []).map((el) => {
            if (el.type === 'row') {
              return { ...el, id: `rw_${Date.now().toString(36)}${Math.random().toString(36).slice(2, 9)}` };
            } else {
              const newPanelId = `pn_${Date.now().toString(36)}${Math.random().toString(36).slice(2, 9)}`;
              return {
                ...el,
                id: newPanelId,
                data: { ...el.data, id: newPanelId },
              };
            }
          }),
          panels: (dashboardData.panels || []).map((p) => ({
            ...p,
            id: `pn_${Date.now().toString(36)}${Math.random().toString(36).slice(2, 9)}`,
          })),
        };
      } else {
        // Import as regular Dashboard
        newDashboard = {
          ...dashboardData,
          id: `db_${Date.now().toString(36)}${Math.random().toString(36).slice(2, 9)}`,
          title: dashboardData.title.includes('(Imported)') ? dashboardData.title : `${dashboardData.title} (Imported)`,
          version: 1,
          createdAt: now,
          updatedAt: now,
          panels: (dashboardData.panels || []).map((p) => ({
            ...p,
            id: `pn_${Date.now().toString(36)}${Math.random().toString(36).slice(2, 9)}`,
          })),
        };

        // If projectId is provided, convert to ProjectDashboard
        if (projectId) {
          newDashboard = {
            ...newDashboard,
            projectId,
            elements: [],
          } as ProjectDashboard;
        }
      }

      set((state) => ({
        dashboards: [...state.dashboards, newDashboard],
      }));

      // Try to sync to backend if it's a project dashboard
      if (projectId && isProjectDashboard(newDashboard)) {
        const content = dashboardToApiContent(newDashboard);
        dashboardsApi.create({
          project_id: projectId,
          title: newDashboard.title,
          description: newDashboard.description,
          tags: newDashboard.tags,
          content,
        }).then((apiDashboard) => {
          // Update with backend-generated ID
          set((state) => ({
            dashboards: state.dashboards.map((d) =>
              d.id === newDashboard.id ? apiDashboardToLocal(apiDashboard) : d
            ),
          }));
        }).catch(() => toast.error(i18n.t('dashboard.store.syncFailed')));
      }

      return newDashboard;
    } catch (error) {
      toast.error(i18n.t('dashboard.store.compressedImportFailed'));
      return null;
    }
  },

  /**
   * Get compression info for a dashboard (for UI display)
   */
  getExportCompressionInfo: async (id: string) => {
    const state = get();
    const dashboard = findDashboard(state, id);
    if (!dashboard) return null;

    try {
      const json = JSON.stringify(dashboard);
      const originalSize = new TextEncoder().encode(json).length;
      const ratio = await getCompressionRatio(json);
      const compressedSize = Math.round(originalSize * ratio);

      return {
        original: originalSize,
        compressed: compressedSize,
        ratio: ratio,
      };
    } catch (error) {
      toast.error(i18n.t('dashboard.store.compressionInfoFailed'));
      return null;
    }
  },
}));

// ==================== Selectors ====================

export const selectProjects = (state: DashboardState) => state.projects;

export const selectProjectById = (id: string) => (state: DashboardState) =>
  state.projects.find((p) => p.id === id);

export const selectDashboards = (state: DashboardState) => state.dashboards;

export const selectDashboardById = (id: string) => (state: DashboardState) =>
  state.dashboards.find((d) => d.id === id);

export const selectDashboardsByProject = (projectId: string) => (state: DashboardState) =>
  state.dashboards.filter(
    (d): d is ProjectDashboard => isProjectDashboard(d) && d.projectId === projectId
  );

export const selectStandaloneDashboards = (state: DashboardState) =>
  state.dashboards.filter((d) => !isProjectDashboard(d));

export const selectPanelById = (dashboardId: string, panelId: string) => (state: DashboardState) => {
  const dashboard = state.dashboards.find((d) => d.id === dashboardId);
  if (!dashboard) return undefined;
  return findPanel(dashboard, panelId);
};

export const selectIsLoading = (state: DashboardState) => state.isLoading;
export const selectError = (state: DashboardState) => state.error;

// Re-export helper for type checking
export { isProjectDashboard };
