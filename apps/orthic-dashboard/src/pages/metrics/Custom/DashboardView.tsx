/**
 * DashboardView - View and edit a custom dashboard
 *
 * Displays panels in a grid layout with:
 * - Collapsible rows (Grafana Row style)
 * - Panel cards with edit/delete actions
 * - Drag-drop panel management
 * - Real-time data rendering using UPlotChartWrapper (same as MetricsExplorer)
 * - Grafana-style time range picker
 */

import React, { useState, useMemo, useCallback, useEffect, useRef } from 'react';
import { useNavigate, useParams, Link } from 'react-router-dom';
import { useTranslation } from 'react-i18next';
import {
  ArrowLeft,
  Plus,
  Pencil,
  RefreshCw,
  Settings,
  Download,
  LayoutGrid,
  Rows,
  Save,
  AlertCircle,
} from 'lucide-react';
import { cn } from '@/lib/utils';
import {
  useDashboardStore,
  selectProjectById,
  selectDashboardById,
} from '@/stores/dashboard';
import { useDashboardPanelsData } from '@/hooks/useDashboardPanelsData';
import { useMetricsRegistry } from '@/hooks/useMetricsRegistry';
import { TimeRangePicker, type TimeRangeValue } from '@/components/TimeRangePicker';
import type { ProjectDashboard, PanelElement } from '@/types/dashboard';
import { isGrafanaExportEnabled } from '@/config/deployment';
import { PanelCard, RowElementCard } from '@/components/dashboard';
import { DropZone } from './components/DropZone';
import { CreateDashboardDialog } from './components/CreateDashboardDialog';
import { ExportDialog } from './components/ExportDialog';
import { ConfirmDialog } from '@/components/ConfirmDialog';

// Default time range value
const DEFAULT_TIME_RANGE: TimeRangeValue = {
  type: 'relative',
  from: 'now-1h',
  to: 'now',
  label: 'Last 1 hour',
};

// Refresh interval options
const refreshOptions = [
  { value: 0, label: 'Off' },
  { value: 30, label: '30s' },
  { value: 60, label: '1m' },
  { value: 300, label: '5m' },
];

export function DashboardView() {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const { projectId, dashboardId } = useParams<{ projectId: string; dashboardId: string }>();

  // Store
  const project = useDashboardStore(selectProjectById(projectId ?? ''));
  const _dashboard = useDashboardStore(selectDashboardById(dashboardId ?? ''));
  const lastFetchedDashboardId = useDashboardStore((state) => state.lastFetchedDashboardId);
  const {
    saveDashboard,
    fetchDashboard,
    fetchProjects,
    deleteElement,
    moveElement,
    updateRowElement,
    updatePanelElement,
    toggleRowElement,
    getElementIndex,
    addRowElement,
  } = useDashboardStore();

  // Type guard: Ensure we're working with a ProjectDashboard (all custom dashboards are ProjectDashboard)
  const dashboard = _dashboard && 'projectId' in _dashboard ? (_dashboard as ProjectDashboard) : null;

  // Local state
  const [timeRangeValue, setTimeRangeValue] = useState<TimeRangeValue>(DEFAULT_TIME_RANGE);
  const [refreshInterval, setRefreshInterval] = useState(30);
  const [showRefreshDropdown, setShowRefreshDropdown] = useState(false);
  const [showEditDialog, setShowEditDialog] = useState(false);
  const [showExportDialog, setShowExportDialog] = useState(false);
  const [showSettingsMenu, setShowSettingsMenu] = useState(false);
  const [showAddMenu, setShowAddMenu] = useState(false);
  const [isSaving, setIsSaving] = useState(false);
  const [hasUnsavedChanges, setHasUnsavedChanges] = useState(false);
  const [versionConflict, setVersionConflict] = useState(false);
  const [isInitialLoading, setIsInitialLoading] = useState(true);

  // Confirm dialog state
  const [confirmDialog, setConfirmDialog] = useState<{
    isOpen: boolean;
    title: string;
    message: string;
    onConfirm: () => void;
  }>({ isOpen: false, title: '', message: '', onConfirm: () => {} });

  // Track original version for conflict detection
  const originalVersionRef = useRef<number | null>(null);
  const dashboardHashRef = useRef<string>('');

  // Fetch project and dashboard only when dashboardId changes or dashboard not in store
  useEffect(() => {
    const loadData = async () => {
      console.log('[DashboardView useEffect v2.0] Triggered', {
        codeVersion: 'FIXED_2024_01_26',
        projectId,
        dashboardId,
        lastFetchedDashboardId,
        hasDashboard: !!dashboard,
        dashboardElementsCount: dashboard?.elements?.length || 0,
      });

      if (!projectId || !dashboardId) {
        setIsInitialLoading(false);
        return;
      }

      // Check if we already fetched this dashboard (using store's lastFetchedDashboardId)
      const dashboardIdChanged = lastFetchedDashboardId !== dashboardId;

      // Also check if we already have the dashboard in store with data
      const hasDashboardData = dashboard && dashboard.id === dashboardId;

      console.log('[DashboardView useEffect] Check fetch condition:', {
        dashboardIdChanged,
        lastFetchedDashboardId,
        currentDashboardId: dashboardId,
        hasDashboardData,
        dashboardElementsCount: dashboard?.elements?.length || 0,
        willFetch: dashboardIdChanged && !hasDashboardData,
      });

      // Skip fetch if:
      // 1. Dashboard ID hasn't changed (lastFetchedDashboardId === dashboardId)
      // OR
      // 2. We already have the dashboard data in store
      if (!dashboardIdChanged || hasDashboardData) {
        console.log('[DashboardView useEffect] Skipping fetch - dashboard already loaded', {
          reason: !dashboardIdChanged ? 'ID not changed' : 'Has data in store',
        });
        setIsInitialLoading(false);
        return;
      }

      console.log('[DashboardView useEffect] Will fetch dashboard');
      setIsInitialLoading(true);

      try {
        // Fetch projects if needed
        await fetchProjects();

        // Fetch dashboard when ID changes
        await fetchDashboard(dashboardId);
      } catch (error) {
        console.error('Failed to load dashboard:', error);
      } finally {
        setIsInitialLoading(false);
      }
    };

    loadData();
  }, [projectId, dashboardId, lastFetchedDashboardId, fetchProjects, fetchDashboard]);

  // Update original version when dashboard loads or ID changes
  useEffect(() => {
    if (dashboard) {
      // Reset tracking when dashboard ID changes or on first load
      if (originalVersionRef.current === null || dashboard.id !== dashboardId) {
        console.log('[DashboardView] Resetting tracking:', {
          dashboardId: dashboard.id,
          version: dashboard.version,
          elementsCount: dashboard.elements?.length || 0,
        });
        originalVersionRef.current = dashboard.version;
        dashboardHashRef.current = JSON.stringify(dashboard);
        setHasUnsavedChanges(false);
      }
    }
  }, [dashboard, dashboardId]);

  // Detect changes
  useEffect(() => {
    if (dashboard && dashboardHashRef.current) {
      const currentHash = JSON.stringify(dashboard);
      const changed = currentHash !== dashboardHashRef.current;
      console.log('[DashboardView] Change detection:', {
        changed,
        elementsCount: dashboard.elements?.length || 0,
        hasOriginalHash: !!dashboardHashRef.current,
      });
      setHasUnsavedChanges(changed);
    }
  }, [dashboard]);

  // Extract all panels from elements for data fetching
  const allPanels = useMemo(() => {
    if (!dashboard) return [];
    return dashboard.elements
      .filter((el): el is PanelElement => el.type === 'panel')
      .map(el => el.data);
  }, [dashboard]);

  // Fetch panel data using the new hook
  const panelsData = useDashboardPanelsData(
    allPanels,
    timeRangeValue,
    refreshInterval > 0 ? refreshInterval : undefined
  );

  // Get metrics registry for display names
  const { data: registryData } = useMetricsRegistry();

  // Create getMetricDisplayName function from registry
  const getMetricDisplayName = useCallback(
    (metricName: string): string | undefined => {
      if (!registryData?.metrics) return undefined;
      const metricInfo = registryData.metrics.find((m) => m.name === metricName);
      return metricInfo?.display_name;
    },
    [registryData]
  );


  // Handle zoom from chart - update time range to absolute (precise to seconds)
  const handleZoom = useCallback((startTs: number, endTs: number) => {
    const startDate = new Date(startTs * 1000);
    const endDate = new Date(endTs * 1000);
    setTimeRangeValue({
      type: 'absolute',
      from: startDate.toISOString().slice(0, 19), // YYYY-MM-DDTHH:mm:ss
      to: endDate.toISOString().slice(0, 19),
    });
  }, []);

  // ==================== New Element-based Handlers ====================
  // ALL HOOKS MUST BE CALLED BEFORE ANY CONDITIONAL RETURNS

  // Handle panel resize
  const handleResizePanel = useCallback(
    (panelId: string, newWidth: number) => {
      if (!dashboardId || !dashboard) return;
      const element = dashboard.elements.find((el) => el.type === 'panel' && el.id === panelId) as PanelElement | undefined;
      if (element) {
        updatePanelElement(dashboardId, panelId, {
          gridPos: { ...element.data.gridPos, w: newWidth },
        });
      }
    },
    [dashboardId, dashboard, updatePanelElement]
  );

  // Handle panel rename
  const handleRenamePanel = useCallback(
    (panelId: string, newTitle: string) => {
      if (dashboardId) {
        updatePanelElement(dashboardId, panelId, { title: newTitle });
      }
    },
    [dashboardId, updatePanelElement]
  );

  // Handle element drop to specific index
  const handleDropElementToIndex = useCallback(
    (elementId: string, targetIndex: number) => {
      if (!dashboardId || !dashboard) return;
      console.log('[handleDropElementToIndex]', { elementId, targetIndex });

      const currentIndex = getElementIndex(dashboardId, elementId);
      if (currentIndex !== -1 && currentIndex !== targetIndex) {
        moveElement(dashboardId, currentIndex, targetIndex);
      }
    },
    [dashboardId, dashboard, getElementIndex, moveElement]
  );

  // Handle panel actions
  const handleAddPanel = useCallback(() => {
    if (!dashboardId || !projectId) return;
    navigate(`/metrics/explorer?dashboardId=${dashboardId}&projectId=${projectId}`);
  }, [dashboardId, projectId, navigate]);

  const handleEditPanel = useCallback((panelId: string) => {
    if (!dashboardId || !projectId) return;
    navigate(`/metrics/explorer?dashboardId=${dashboardId}&panelId=${panelId}&projectId=${projectId}`);
  }, [dashboardId, projectId, navigate]);

  const handleDeletePanel = useCallback(
    (panelId: string) => {
      if (!dashboardId) return;
      setConfirmDialog({
        isOpen: true,
        title: t('metrics.deletePanel', 'Delete Panel'),
        message: t('metrics.confirmDeletePanel', 'Are you sure you want to delete this panel?'),
        onConfirm: () => {
          deleteElement(dashboardId, panelId);
          setConfirmDialog((prev) => ({ ...prev, isOpen: false }));
        },
      });
    },
    [dashboardId, deleteElement, t]
  );

  // Handle row actions
  const handleAddRow = useCallback(() => {
    if (dashboardId) {
      addRowElement(dashboardId, t('metrics.newRow', 'New Row'));
    }
  }, [dashboardId, addRowElement, t]);

  const handleToggleRow = useCallback(
    (rowId: string) => {
      if (dashboardId) {
        toggleRowElement(dashboardId, rowId);
      }
    },
    [dashboardId, toggleRowElement]
  );

  const handleRenameRow = useCallback(
    (rowId: string, newTitle: string) => {
      if (dashboardId) {
        updateRowElement(dashboardId, rowId, { title: newTitle });
      }
    },
    [dashboardId, updateRowElement]
  );

  const handleDeleteRow = useCallback(
    (rowId: string) => {
      if (!dashboardId) return;
      setConfirmDialog({
        isOpen: true,
        title: t('metrics.deleteRow', 'Delete Row'),
        message: t('metrics.confirmDeleteRow', 'Are you sure you want to delete this row?'),
        onConfirm: () => {
          deleteElement(dashboardId, rowId);
          setConfirmDialog((prev) => ({ ...prev, isOpen: false }));
        },
      });
    },
    [dashboardId, deleteElement, t]
  );

  // Handle element swapping (simplified - just swap indices)
  const handleSwapElements = useCallback(
    (targetElementId: string, draggedElementId: string) => {
      if (!dashboardId || !dashboard || targetElementId === draggedElementId) return;

      console.log('[handleSwapElements]', { targetElementId, draggedElementId });

      const targetIndex = getElementIndex(dashboardId, targetElementId);
      const draggedIndex = getElementIndex(dashboardId, draggedElementId);

      if (targetIndex !== -1 && draggedIndex !== -1) {
        // Move dragged element to target position
        moveElement(dashboardId, draggedIndex, targetIndex);
      }
    },
    [dashboardId, dashboard, getElementIndex, moveElement]
  );

  const handleSaveDashboard = useCallback(async () => {
    if (!dashboard || !dashboardId) return;

    setIsSaving(true);
    setVersionConflict(false);

    try {
      const savedDashboard = await saveDashboard(dashboardId);

      if (savedDashboard) {
        originalVersionRef.current = savedDashboard.version;
        dashboardHashRef.current = JSON.stringify(savedDashboard);
        setHasUnsavedChanges(false);
      }
    } catch (error) {
      console.error('Failed to save dashboard:', error);
      alert(t('metrics.saveFailed', 'Failed to save dashboard. Please try again.'));
    } finally {
      setIsSaving(false);
    }
  }, [dashboard, dashboardId, saveDashboard, t]);

  // ==================== Early Returns (AFTER ALL HOOKS) ====================

  // Loading state - show loading spinner while initially fetching
  if (isInitialLoading) {
    return (
      <div className="flex items-center justify-center h-full">
        <div className="flex flex-col items-center gap-3">
          <div className="animate-spin rounded-full h-8 w-8 border-b-2 border-primary-600"></div>
          <span className="text-sm text-gray-500 dark:text-gray-400">
            {t('common.loading', 'Loading...')}
          </span>
        </div>
      </div>
    );
  }

  // Only show "not found" after loading is complete AND we still don't have data
  // Wait a moment for selectors to update after fetch completes
  if (!projectId || !dashboardId) {
    return (
      <div className="p-6 text-center">
        <p className="text-gray-500 dark:text-gray-400">
          {t('metrics.dashboardNotFound', 'Dashboard not found')}
        </p>
        <Link to="/metrics/custom" className="text-primary-600 hover:underline mt-2 inline-block">
          {t('metrics.backToProjects', 'Back to projects')}
        </Link>
      </div>
    );
  }

  // If loading finished but selectors haven't updated yet, show loading
  if (!project || !dashboard) {
    return (
      <div className="flex items-center justify-center h-full">
        <div className="flex flex-col items-center gap-3">
          <div className="animate-spin rounded-full h-8 w-8 border-b-2 border-primary-600"></div>
          <span className="text-sm text-gray-500 dark:text-gray-400">
            {t('common.loading', 'Loading...')}
          </span>
        </div>
      </div>
    );
  }

  return (
    <div className="h-full flex flex-col">
      {/* Header */}
      <div className="flex items-center justify-between px-4 py-2 bg-white dark:bg-gray-800 border-b border-gray-200 dark:border-gray-700">
        <div className="flex items-center gap-3">
          <Link
            to={`/metrics/custom/${projectId}`}
            className="p-1 text-gray-400 hover:text-gray-600 dark:hover:text-gray-300 hover:bg-gray-100 dark:hover:bg-gray-700 rounded transition-colors"
          >
            <ArrowLeft className="w-4 h-4" />
          </Link>
          <div className="flex items-center gap-2">
            <h1 className="text-sm font-medium text-gray-900 dark:text-gray-100">
              {dashboard.title}
            </h1>
            <button
              onClick={() => setShowEditDialog(true)}
              className="p-0.5 text-gray-400 hover:text-gray-600 dark:hover:text-gray-300"
            >
              <Pencil className="w-3.5 h-3.5" />
            </button>
            <span className="text-xs text-gray-400 dark:text-gray-500">
              {project.name}
            </span>
          </div>
        </div>

        <div className="flex items-center gap-2">
          {/* Add menu - Grafana style */}
          <div className="relative">
            <button
              onClick={() => setShowAddMenu(!showAddMenu)}
              className="flex items-center gap-1.5 px-3 py-1.5 text-sm bg-slate-700 border border-slate-600 rounded text-slate-200 hover:bg-slate-600 hover:border-slate-500 transition-colors"
            >
              <Plus className="w-4 h-4" />
              <span>{t('common.add', 'Add')}</span>
            </button>
            {showAddMenu && (
              <>
                <div className="fixed inset-0 z-10" onClick={() => setShowAddMenu(false)} />
                <div className="absolute left-0 top-full mt-1 z-20 bg-slate-800 border border-slate-600 rounded-lg shadow-lg py-1 min-w-[160px]">
                  <button
                    onClick={() => {
                      handleAddPanel();
                      setShowAddMenu(false);
                    }}
                    className="w-full flex items-center gap-2 px-3 py-2 text-sm text-slate-200 hover:bg-slate-700"
                  >
                    <LayoutGrid className="w-4 h-4" />
                    {t('metrics.visualization', 'Visualization')}
                  </button>
                  <button
                    onClick={() => {
                      handleAddRow();
                      setShowAddMenu(false);
                    }}
                    className="w-full flex items-center gap-2 px-3 py-2 text-sm text-slate-200 hover:bg-slate-700"
                  >
                    <Rows className="w-4 h-4" />
                    {t('metrics.row', 'Row')}
                  </button>
                </div>
              </>
            )}
          </div>

          {/* Save button with version conflict warning */}
          <div className="flex items-center gap-2">
            <button
              onClick={handleSaveDashboard}
              disabled={isSaving || !hasUnsavedChanges}
              className={cn(
                'p-1.5 rounded-md transition-colors',
                hasUnsavedChanges
                  ? 'text-slate-200 hover:text-white hover:bg-slate-700'
                  : 'text-slate-600 cursor-not-allowed'
              )}
              title={t('common.save', 'Save')}
            >
              <Save className={cn('w-5 h-5', isSaving && 'animate-pulse')} />
            </button>
            {versionConflict && (
              <div className="flex items-center gap-1 text-xs text-yellow-400">
                <AlertCircle className="w-4 h-4" />
                <span>{t('metrics.versionConflict', 'Version conflict - Please reload')}</span>
              </div>
            )}
            {hasUnsavedChanges && !versionConflict && (
              <span className="text-xs text-slate-400">
                {t('metrics.unsavedChanges', 'Unsaved changes')}
              </span>
            )}
          </div>

          {/* Settings menu - only show if Grafana export is enabled (private deployment) */}
          {isGrafanaExportEnabled() && (
            <>
              <div className="relative">
                <button
                  onClick={() => setShowSettingsMenu(!showSettingsMenu)}
                  className="p-1.5 text-slate-400 hover:text-slate-200 hover:bg-slate-700 rounded-md transition-colors"
                >
                  <Settings className="w-5 h-5" />
                </button>
                {showSettingsMenu && (
                  <>
                    <div className="fixed inset-0 z-10" onClick={() => setShowSettingsMenu(false)} />
                    <div className="absolute right-0 top-full mt-1 z-20 bg-slate-800 border border-slate-600 rounded-lg shadow-lg py-1 min-w-[160px]">
                      <button
                        onClick={() => {
                          setShowExportDialog(true);
                          setShowSettingsMenu(false);
                        }}
                        className="w-full flex items-center gap-2 px-3 py-2 text-sm text-slate-200 hover:bg-slate-700"
                      >
                        <Download className="w-4 h-4" />
                        {t('metrics.exportGrafana', 'Export to Grafana')}
                      </button>
                    </div>
                  </>
                )}
              </div>

              <span className="text-slate-600">|</span>
            </>
          )}

          {/* Time range picker - Grafana style */}
          <TimeRangePicker value={timeRangeValue} onChange={setTimeRangeValue} />

          {/* Refresh dropdown */}
          <div className="relative">
            <button
              onClick={() => setShowRefreshDropdown(!showRefreshDropdown)}
              className="flex items-center gap-2 px-3 py-1.5 text-sm bg-slate-700 border border-slate-600 rounded text-slate-200 hover:bg-slate-600 hover:border-slate-500 transition-colors"
            >
              <RefreshCw className="w-4 h-4 text-slate-400" />
              <span>{refreshOptions.find((o) => o.value === refreshInterval)?.label || 'Off'}</span>
            </button>
            {showRefreshDropdown && (
              <>
                <div className="fixed inset-0 z-10" onClick={() => setShowRefreshDropdown(false)} />
                <div className="absolute right-0 top-full mt-1 z-20 bg-slate-800 border border-slate-600 rounded-lg shadow-lg py-1 min-w-[100px]">
                  {refreshOptions.map((option) => (
                    <button
                      key={option.value}
                      onClick={() => {
                        setRefreshInterval(option.value);
                        setShowRefreshDropdown(false);
                      }}
                      className={cn(
                        'w-full px-4 py-2 text-left text-sm hover:bg-slate-700',
                        refreshInterval === option.value
                          ? 'text-indigo-400 font-medium'
                          : 'text-slate-200'
                      )}
                    >
                      {option.label}
                    </button>
                  ))}
                </div>
              </>
            )}
          </div>
        </div>
      </div>

      {/* Dashboard content - Grafana-style compact layout */}
      <div className="flex-1 overflow-auto bg-slate-900 p-2">
        {!dashboard.elements || dashboard.elements.length === 0 ? (
          <div className="flex flex-col items-center justify-center h-full p-6">
            <div className="flex flex-col items-center justify-center py-16 bg-slate-800 rounded-xl border border-slate-700">
              <LayoutGrid className="w-16 h-16 text-slate-600 mb-4" />
              <h3 className="text-lg font-medium text-slate-100 mb-2">
                {t('metrics.noPanels', 'No panels yet')}
              </h3>
              <p className="text-sm text-slate-400 mb-6 text-center max-w-md">
                {t(
                  'metrics.noPanelsDescription',
                  'Add panels to visualize your metrics. You can also add rows to organize panels into groups.'
                )}
              </p>
              <div className="flex gap-3">
                <button
                  onClick={handleAddRow}
                  className="flex items-center gap-2 px-4 py-2 text-sm font-medium text-slate-200 bg-slate-700 border border-slate-600 rounded-lg hover:bg-slate-600 transition-colors"
                >
                  <Rows className="w-4 h-4" />
                  {t('metrics.addRow', 'Add Row')}
                </button>
                <button
                  onClick={handleAddPanel}
                  className="flex items-center gap-2 px-4 py-2 text-sm font-medium text-white bg-indigo-600 rounded-lg hover:bg-indigo-700 transition-colors"
                >
                  <Plus className="w-4 h-4" />
                  {t('metrics.addPanel', 'Add Panel')}
                </button>
              </div>
            </div>
          </div>
        ) : (
          <div className="space-y-1">
            {/* Render elements grouped by rows for auto-fill layout */}
            <DropZone targetY={0} onDropPanel={(id) => handleDropElementToIndex(id, 0)} />
            {(() => {
              const sections: React.ReactNode[] = [];
              let i = 0;

              while (i < dashboard.elements.length) {
                const element = dashboard.elements[i];

                if (element.type === 'row') {
                  // Render row
                  sections.push(
                    <React.Fragment key={`row-${element.id}-${i}`}>
                      <RowElementCard
                        row={element}
                        onToggle={() => handleToggleRow(element.id)}
                        onRename={(newTitle) => handleRenameRow(element.id, newTitle)}
                        onDelete={() => handleDeleteRow(element.id)}
                      />
                      <DropZone
                        targetY={i + 1}
                        onDropPanel={(id) => handleDropElementToIndex(id, i + 1)}
                      />
                    </React.Fragment>
                  );

                  // Collect panels after this row (until next row or end)
                  const rowPanels: { element: PanelElement; idx: number }[] = [];
                  let j = i + 1;
                  while (j < dashboard.elements.length && dashboard.elements[j].type === 'panel') {
                    rowPanels.push({ element: dashboard.elements[j] as PanelElement, idx: j });
                    j++;
                  }

                  // Render panels in this row (if not collapsed)
                  if (!element.collapsed && rowPanels.length > 0) {
                    sections.push(
                      <div key={`panels-row-${element.id}`} className="grid grid-cols-24 gap-1">
                        {rowPanels.map(({ element: panelElement, idx }) => (
                          <React.Fragment key={`panel-${panelElement.id}-${idx}`}>
                            <div
                              style={{
                                gridColumn: `span ${Math.min(panelElement.data.gridPos.w, 24)}`,
                              }}
                            >
                              <PanelCard
                                panel={panelElement.data}
                                onEdit={() => handleEditPanel(panelElement.id)}
                                onDelete={() => handleDeletePanel(panelElement.id)}
                                onRename={(newTitle) => handleRenamePanel(panelElement.id, newTitle)}
                                isInRow={true}
                                queries={panelsData.get(panelElement.id)?.queries}
                                batchResults={panelsData.get(panelElement.id)?.batchResults}
                                config={panelsData.get(panelElement.id)?.config}
                                timeRangeValue={timeRangeValue}
                                isLoading={panelsData.get(panelElement.id)?.isLoading}
                                getMetricDisplayName={getMetricDisplayName}
                                onZoom={handleZoom}
                              />
                            </div>
                          </React.Fragment>
                        ))}
                      </div>
                    );

                    // Add drop zones after each panel in the row
                    rowPanels.forEach(({ idx }) => {
                      sections.push(
                        <DropZone
                          key={`dropzone-${idx + 1}`}
                          targetY={idx + 1}
                          onDropPanel={(id) => handleDropElementToIndex(id, idx + 1)}
                        />
                      );
                    });
                  }

                  i = j; // Skip to next row or end
                } else if (element.type === 'panel') {
                  // Top-level panel (not in any row)
                  sections.push(
                    <React.Fragment key={`panel-top-${element.id}-${i}`}>
                      <div className="grid grid-cols-24 gap-1">
                        <div
                          style={{
                            gridColumn: `span ${Math.min(element.data.gridPos.w, 24)}`,
                          }}
                        >
                          <PanelCard
                            panel={element.data}
                            onEdit={() => handleEditPanel(element.id)}
                            onDelete={() => handleDeletePanel(element.id)}
                            onResize={(width) => handleResizePanel(element.id, width)}
                            onRename={(newTitle) => handleRenamePanel(element.id, newTitle)}
                            onSwapWithPanel={(draggedId) => handleSwapElements(element.id, draggedId)}
                            isInRow={false}
                            queries={panelsData.get(element.id)?.queries}
                            batchResults={panelsData.get(element.id)?.batchResults}
                            config={panelsData.get(element.id)?.config}
                            timeRangeValue={timeRangeValue}
                            isLoading={panelsData.get(element.id)?.isLoading}
                            getMetricDisplayName={getMetricDisplayName}
                            onZoom={handleZoom}
                          />
                        </div>
                      </div>
                      <DropZone
                        targetY={i + 1}
                        onDropPanel={(id) => handleDropElementToIndex(id, i + 1)}
                      />
                    </React.Fragment>
                  );
                  i++;
                }
              }

              return sections;
            })()}
          </div>
        )}
      </div>

      {/* Dialogs */}
      <CreateDashboardDialog
        isOpen={showEditDialog}
        onClose={() => setShowEditDialog(false)}
        projectId={projectId}
        editingDashboardId={dashboardId}
      />

      <ExportDialog
        isOpen={showExportDialog}
        onClose={() => setShowExportDialog(false)}
        dashboardId={dashboardId}
      />

      <ConfirmDialog
        isOpen={confirmDialog.isOpen}
        onClose={() => setConfirmDialog((prev) => ({ ...prev, isOpen: false }))}
        onConfirm={confirmDialog.onConfirm}
        title={confirmDialog.title}
        message={confirmDialog.message}
        confirmText={t('common.delete', 'Delete')}
        cancelText={t('common.cancel', 'Cancel')}
        variant="danger"
      />
    </div>
  );
}
