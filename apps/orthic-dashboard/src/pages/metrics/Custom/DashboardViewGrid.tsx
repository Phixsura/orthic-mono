/**
 * DashboardViewGrid - Grafana-style grid layout using react-grid-layout
 *
 * Features:
 * - Free-form panel placement
 * - Drag and resize panels
 * - Compact vertical layout
 * - 24-column grid system
 */

import { useState, useMemo, useCallback, useEffect, useRef } from 'react';
import { useNavigate, useParams, Link } from 'react-router-dom';
import { useTranslation } from 'react-i18next';
import {
  ArrowLeft,
  Plus,
  Pencil,
  RefreshCw,
  LayoutGrid,
  Save,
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
import type { ProjectDashboard, PanelElement, RowElement } from '@/types/dashboard';
import {
  GRID_BREAKPOINTS,
  GRID_COLS,
  GRID_ROW_HEIGHT,
  GRID_MARGIN_CUSTOM,
  GRID_CONTAINER_PADDING,
} from '@/types/dashboardLimits';
import { PanelCard, RowElementCard } from '@/components/dashboard';
import { CreateDashboardDialog } from './components/CreateDashboardDialog';
import { ExportDialog } from './components/ExportDialog';
import { ConfirmDialog } from '@/components/ConfirmDialog';
import { ResponsiveReactGridLayout, WidthProvider, type LayoutItem } from 'react-grid-layout/legacy';
import 'react-grid-layout/css/styles.css';
import 'react-resizable/css/styles.css';
import './dashboard-grid.css';

// Responsive grid layout with auto width detection
const ResponsiveGrid = WidthProvider(ResponsiveReactGridLayout);

// Default time range
const DEFAULT_TIME_RANGE: TimeRangeValue = {
  type: 'relative',
  from: 'now-1h',
  to: 'now',
  label: 'Last 1 hour',
};

const refreshOptions = [
  { value: 0, label: 'Off' },
  { value: 30, label: '30s' },
  { value: 60, label: '1m' },
  { value: 300, label: '5m' },
];

export function DashboardViewGrid() {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const { projectId, dashboardId } = useParams<{ projectId: string; dashboardId: string }>();

  // Store
  const project = useDashboardStore(selectProjectById(projectId ?? ''));
  const _dashboard = useDashboardStore(selectDashboardById(dashboardId ?? ''));
  const {
    saveDashboard,
    fetchDashboard,
    fetchProjects,
    toggleRowElement,
    updateRowElement,
    deleteElement,
    addRowElement,
    updateLayoutPositions,
    updatePanelElement,
    duplicatePanel,
  } = useDashboardStore();

  const dashboard = _dashboard && 'projectId' in _dashboard ? (_dashboard as ProjectDashboard) : null;

  // Local state
  const [timeRangeValue, setTimeRangeValue] = useState<TimeRangeValue>(DEFAULT_TIME_RANGE);
  const [refreshInterval, setRefreshInterval] = useState(30);
  const [showRefreshDropdown, setShowRefreshDropdown] = useState(false);
  const [showAddDropdown, setShowAddDropdown] = useState(false);
  const [showEditDialog, setShowEditDialog] = useState(false);
  const [showExportDialog, setShowExportDialog] = useState(false);
  const [isSaving, setIsSaving] = useState(false);
  const [hasUnsavedChanges, setHasUnsavedChanges] = useState(false);
  const [isInitialLoading, setIsInitialLoading] = useState(true);
  const [confirmDialog, setConfirmDialog] = useState<{
    isOpen: boolean;
    title: string;
    message: string;
    onConfirm: () => void;
  }>({ isOpen: false, title: '', message: '', onConfirm: () => {} });

  // Grid container ref
  const gridContainerRef = useRef<HTMLDivElement>(null);

  // Fetch dashboard
  useEffect(() => {
    const loadData = async () => {
      if (!projectId || !dashboardId) {
        setIsInitialLoading(false);
        return;
      }

      setIsInitialLoading(true);
      try {
        await fetchProjects();
        await fetchDashboard(dashboardId);
      } catch (error) {
        console.error('Failed to load dashboard:', error);
      } finally {
        setIsInitialLoading(false);
      }
    };

    loadData();
  }, [projectId, dashboardId, fetchProjects, fetchDashboard]);

  // Note: WidthProvider automatically handles grid width calculation

  // Grafana-style: Build single layout with both rows and panels
  // Rows are grid items with w:24, h:1, isDraggable:collapsed, isResizable:false
  // When a row is collapsed, its panels are stored in row.panels (not in main elements array)
  const { allPanels, gridLayout, elementMap } = useMemo(() => {
    if (!dashboard || !('elements' in dashboard)) {
      return { allPanels: [], gridLayout: [], elementMap: new Map() };
    }

    const panels: typeof dashboard.panels = [];
    const layout: LayoutItem[] = [];
    const elemMap = new Map<string, { type: 'row' | 'panel'; data: RowElement | PanelElement }>();

    // Grafana-style: When a row is collapsed, its panels are already removed
    // from the elements array and stored in row.panels. No filtering needed here.
    for (const element of dashboard.elements) {
      if (element.type === 'row') {
        elemMap.set(element.id, { type: 'row', data: element });

        // Grafana-style: Row is a grid item with full width, height 1
        layout.push({
          i: element.id,
          x: element.gridPos?.x ?? 0,
          y: element.gridPos?.y ?? 0,
          w: element.gridPos?.w ?? 24,
          h: element.gridPos?.h ?? 1,
          minH: 1,
          maxH: 1,
          isResizable: false,  // Rows can't be resized
          isDraggable: element.collapsed,  // Only draggable when collapsed
        });
      } else if (element.type === 'panel') {
        const panel = element.data;
        elemMap.set(element.id, { type: 'panel', data: element });
        panels.push(panel);

        // Add panel to layout
        layout.push({
          i: element.id,
          x: panel.gridPos.x,
          y: panel.gridPos.y,
          w: panel.gridPos.w,
          h: panel.gridPos.h,
          minW: 2,
          minH: 2,
          maxW: 24,
          isResizable: true,
          isDraggable: true,
        });
      }
    }

    return { allPanels: panels, gridLayout: layout, elementMap: elemMap };
  }, [dashboard]);

  // Fetch panel data
  const panelsData = useDashboardPanelsData(
    allPanels,
    timeRangeValue,
    refreshInterval > 0 ? refreshInterval : undefined
  );

  // Get metrics registry
  const { data: registryData } = useMetricsRegistry();
  const getMetricDisplayName = useCallback(
    (metricName: string): string | undefined => {
      if (!registryData?.metrics) return undefined;
      const metricInfo = registryData.metrics.find((m) => m.name === metricName);
      return metricInfo?.display_name;
    },
    [registryData]
  );

  // Grafana-style: Track breakpoint for disabling drag on mobile
  const [isMobile, setIsMobile] = useState(false);

  const handleBreakpointChange = useCallback((newBreakpoint: string) => {
    // Disable drag/resize on small screens (Grafana approach)
    setIsMobile(newBreakpoint === 'xs' || newBreakpoint === 'xxs');
  }, []);

  // Grafana-style: Handle all layout changes (drag, resize) in one place
  // Updates all positions and sorts elements by position
  const handleLayoutChange = useCallback(
    (layout: readonly LayoutItem[]) => {
      if (!dashboardId) return;

      // Convert layout to the format expected by updateLayoutPositions
      const positions = layout.map(item => ({
        i: item.i,
        x: item.x,
        y: item.y,
        w: item.w,
        h: item.h,
      }));

      updateLayoutPositions(dashboardId, positions);
      setHasUnsavedChanges(true);
    },
    [dashboardId, updateLayoutPositions]
  );

  // Track if layout was initialized to avoid unnecessary updates on first render
  const isLayoutInitialized = useRef(false);

  // Reset isLayoutInitialized when dashboard changes
  useEffect(() => {
    isLayoutInitialized.current = false;
  }, [dashboardId]);

  // Debounced layout change to avoid too many updates during drag
  const handleLayoutChangeDebounced = useCallback(
    (layout: readonly LayoutItem[], _layouts: Partial<Record<string, readonly LayoutItem[]>>) => {
      // Skip first render
      if (!isLayoutInitialized.current) {
        isLayoutInitialized.current = true;
        return;
      }
      handleLayoutChange(layout);
    },
    [handleLayoutChange]
  );

  // Handle zoom
  const handleZoom = useCallback((startTs: number, endTs: number) => {
    const startDate = new Date(startTs * 1000);
    const endDate = new Date(endTs * 1000);
    setTimeRangeValue({
      type: 'absolute',
      from: startDate.toISOString().slice(0, 19),
      to: endDate.toISOString().slice(0, 19),
    });
  }, []);

  // Handle save
  const handleSaveDashboard = useCallback(async () => {
    if (!dashboard || !dashboardId) return;

    setIsSaving(true);
    try {
      await saveDashboard(dashboardId);
      setHasUnsavedChanges(false);
    } catch (error) {
      console.error('Failed to save dashboard:', error);
      alert(t('metrics.saveFailed', 'Failed to save dashboard'));
    } finally {
      setIsSaving(false);
    }
  }, [dashboard, dashboardId, saveDashboard, t]);

  // Handle panel actions
  const handleAddPanel = useCallback(() => {
    navigate(`/metrics/explorer?dashboardId=${dashboardId}&projectId=${projectId}`);
  }, [dashboardId, projectId, navigate]);

  const handleEditPanel = useCallback((panelId: string) => {
    navigate(`/metrics/explorer?dashboardId=${dashboardId}&panelId=${panelId}&projectId=${projectId}`);
  }, [dashboardId, projectId, navigate]);

  // Handle row actions
  const handleToggleRow = useCallback((rowId: string) => {
    if (!dashboardId) return;
    toggleRowElement(dashboardId, rowId);
    setHasUnsavedChanges(true);
  }, [dashboardId, toggleRowElement]);

  const handleRenameRow = useCallback((rowId: string, newTitle: string) => {
    if (!dashboardId) return;
    updateRowElement(dashboardId, rowId, { title: newTitle });
    setHasUnsavedChanges(true);
  }, [dashboardId, updateRowElement]);

  const handleDeleteRow = useCallback((rowId: string, rowTitle: string) => {
    if (!dashboardId) return;
    // Show confirmation dialog (consistent with panel delete)
    setConfirmDialog({
      isOpen: true,
      title: t('metrics.deleteRow', 'Delete Row'),
      message: t('metrics.confirmDeleteRow', 'Are you sure you want to delete the row "{{title}}"? Panels in this row will not be deleted.', { title: rowTitle }),
      onConfirm: () => {
        deleteElement(dashboardId, rowId);
        setHasUnsavedChanges(true);
        setConfirmDialog((prev) => ({ ...prev, isOpen: false }));
      },
    });
  }, [dashboardId, deleteElement, t]);

  const handleAddRow = useCallback(() => {
    if (!dashboardId) return;
    // Find existing rows to generate unique name
    const existingRows = dashboard?.elements?.filter(el => el.type === 'row') || [];
    const rowCount = existingRows.length;
    const rowTitle = t('metrics.newRow', 'Row') + ` ${rowCount + 1}`;

    addRowElement(dashboardId, rowTitle);
    setHasUnsavedChanges(true);
    setShowAddDropdown(false);
  }, [dashboardId, dashboard, addRowElement, t]);

  // Handle panel rename
  const handleRenamePanel = useCallback((panelId: string, newTitle: string) => {
    if (!dashboardId) return;
    updatePanelElement(dashboardId, panelId, { title: newTitle });
    setHasUnsavedChanges(true);
  }, [dashboardId, updatePanelElement]);

  // Handle panel duplicate
  const handleDuplicatePanel = useCallback((panelId: string) => {
    if (!dashboardId) return;
    duplicatePanel(dashboardId, panelId);
    setHasUnsavedChanges(true);
  }, [dashboardId, duplicatePanel]);

  // Loading state - Elegant skeleton
  if (isInitialLoading) {
    return (
      <div className="h-full flex flex-col bg-slate-50">
        {/* Header skeleton */}
        <div className="flex items-center justify-between px-4 py-1.5 bg-white border-b border-slate-200">
          <div className="flex items-center gap-2">
            <div className="w-6 h-6 bg-slate-200 rounded animate-pulse" />
            <div className="h-4 w-32 bg-slate-200 rounded animate-pulse" />
            <div className="h-3 w-20 bg-slate-100 rounded animate-pulse" />
          </div>
          <div className="flex items-center gap-2">
            <div className="h-7 w-16 bg-slate-200 rounded animate-pulse" />
            <div className="h-7 w-24 bg-slate-200 rounded animate-pulse" />
          </div>
        </div>
        {/* Content skeleton */}
        <div className="flex-1 p-4 bg-gradient-to-br from-slate-50 to-slate-100/50">
          <div className="grid grid-cols-2 gap-4">
            {[1, 2, 3, 4].map((i) => (
              <div key={i} className="h-48 bg-white rounded-xl border border-slate-200 animate-pulse">
                <div className="h-8 border-b border-slate-100 bg-slate-50 rounded-t-xl" />
                <div className="p-4">
                  <div className="h-24 bg-slate-100 rounded" />
                </div>
              </div>
            ))}
          </div>
        </div>
      </div>
    );
  }

  if (!projectId || !dashboardId || !project || !dashboard) {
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

  return (
    <div className="h-full flex flex-col bg-slate-50">
      {/* Header - Compact single-line design */}
        <div className="flex items-center justify-between px-4 py-1.5 bg-white border-b border-slate-200">
          <div className="flex items-center gap-2">
            <Link
              to={`/metrics/custom/${projectId}`}
              className="p-1 text-slate-400 hover:text-slate-600 hover:bg-slate-100 rounded transition-colors"
            >
              <ArrowLeft className="w-4 h-4" />
            </Link>
            <h1 className="text-sm font-medium text-slate-800">
              {dashboard.title}
            </h1>
            <button
              onClick={() => setShowEditDialog(true)}
              className="p-0.5 text-slate-400 hover:text-indigo-600 rounded transition-colors"
              title={t('common.edit', 'Edit')}
            >
              <Pencil className="w-3.5 h-3.5" />
            </button>
            <span className="text-xs text-slate-400">
              {project.name}
            </span>
          </div>

          <div className="flex items-center gap-2">
            {/* Add dropdown - Primary action */}
            <div className="relative">
              <button
                onClick={() => setShowAddDropdown(!showAddDropdown)}
                className="flex items-center gap-1.5 px-2.5 py-1 text-sm font-medium bg-indigo-600 text-white rounded hover:bg-indigo-700 transition-colors"
              >
                <Plus className="w-3.5 h-3.5" />
                <span>{t('common.add', 'Add')}</span>
              </button>
              {showAddDropdown && (
                <>
                  <div className="fixed inset-0 z-10" onClick={() => setShowAddDropdown(false)} />
                  <div className="absolute left-0 top-full mt-2 z-20 bg-white border border-slate-200 rounded-xl shadow-lg py-1.5 min-w-[160px] animate-in fade-in slide-in-from-top-2 duration-200">
                    <button
                      onClick={() => {
                        handleAddPanel();
                        setShowAddDropdown(false);
                      }}
                      className="w-full px-4 py-2.5 text-left text-sm text-slate-700 hover:bg-slate-50 hover:text-indigo-600 transition-colors"
                    >
                      {t('metrics.addPanel', 'Add Panel')}
                    </button>
                    <button
                      onClick={handleAddRow}
                      className="w-full px-4 py-2.5 text-left text-sm text-slate-700 hover:bg-slate-50 hover:text-indigo-600 transition-colors"
                    >
                      {t('metrics.addRow', 'Add Row')}
                    </button>
                  </div>
                </>
              )}
            </div>

            {/* Save button with indicator */}
            <button
              onClick={handleSaveDashboard}
              disabled={isSaving || !hasUnsavedChanges}
              className={cn(
                'p-1.5 rounded transition-colors',
                hasUnsavedChanges
                  ? 'text-indigo-600 hover:bg-indigo-50'
                  : 'text-slate-300 cursor-not-allowed'
              )}
              title={hasUnsavedChanges ? t('common.save', 'Save') : t('metrics.noChanges', 'No changes')}
            >
              <Save className={cn('w-4 h-4', isSaving && 'animate-spin')} />
            </button>

            <div className="w-px h-5 bg-slate-200" />

            {/* Time range picker */}
            <TimeRangePicker value={timeRangeValue} onChange={setTimeRangeValue} />

            {/* Refresh dropdown */}
            <div className="relative">
              <button
                onClick={() => setShowRefreshDropdown(!showRefreshDropdown)}
                className="flex items-center gap-1.5 px-2 py-1 text-sm bg-white border border-slate-200 rounded text-slate-600 hover:bg-slate-50 transition-colors"
              >
                <RefreshCw className={cn('w-3.5 h-3.5', refreshInterval > 0 ? 'text-emerald-500' : 'text-slate-400')} />
                <span>{refreshOptions.find((o) => o.value === refreshInterval)?.label || 'Off'}</span>
              </button>
              {showRefreshDropdown && (
                <>
                  <div className="fixed inset-0 z-10" onClick={() => setShowRefreshDropdown(false)} />
                  <div className="absolute right-0 top-full mt-2 z-20 bg-white border border-slate-200 rounded-xl shadow-lg py-1.5 min-w-[120px] animate-in fade-in slide-in-from-top-2 duration-200">
                    {refreshOptions.map((option) => (
                      <button
                        key={option.value}
                        onClick={() => {
                          setRefreshInterval(option.value);
                          setShowRefreshDropdown(false);
                        }}
                        className={cn(
                          'w-full px-4 py-2.5 text-left text-sm transition-colors',
                          refreshInterval === option.value
                            ? 'text-indigo-600 bg-indigo-50 font-medium'
                            : 'text-slate-700 hover:bg-slate-50'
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

      {/* Dashboard content - Light, airy background, no horizontal scroll */}
      <div className="flex-1 overflow-y-auto overflow-x-hidden bg-gradient-to-br from-slate-50 to-slate-100/50 p-4" ref={gridContainerRef}>
        {!dashboard.elements || dashboard.elements.length === 0 ? (
          <div className="flex flex-col items-center justify-center h-full">
            {/* Empty state with elegant design */}
            <div className="flex flex-col items-center p-12 bg-white rounded-2xl border-2 border-dashed border-slate-200 max-w-md">
              <div className="w-16 h-16 flex items-center justify-center bg-indigo-50 rounded-2xl mb-6">
                <LayoutGrid className="w-8 h-8 text-indigo-500" />
              </div>
              <h3 className="text-lg font-semibold text-slate-900 mb-2">
                {t('metrics.noPanels', 'No panels yet')}
              </h3>
              <p className="text-sm text-slate-500 mb-8 text-center leading-relaxed">
                {t(
                  'metrics.noPanelsDescription',
                  'Add panels to visualize your metrics and build your custom dashboard.'
                )}
              </p>
              <button
                onClick={handleAddPanel}
                className="flex items-center gap-2 px-5 py-2.5 text-sm font-medium text-white bg-indigo-600 rounded-xl hover:bg-indigo-700 shadow-sm hover:shadow-md transition-all duration-200"
              >
                <Plus className="w-4 h-4" />
                {t('metrics.addPanel', 'Add Panel')}
              </button>
            </div>
          </div>
        ) : (
          // Grafana-style: Single ResponsiveGrid containing both rows and panels
          // Note: Grafana uses fixed 24 columns and disables drag/resize on mobile
          <ResponsiveGrid
            className="layout"
            layouts={{ lg: gridLayout, md: gridLayout, sm: gridLayout, xs: gridLayout, xxs: gridLayout }}
            breakpoints={GRID_BREAKPOINTS}
            cols={GRID_COLS}
            rowHeight={GRID_ROW_HEIGHT}
            margin={GRID_MARGIN_CUSTOM}
            containerPadding={GRID_CONTAINER_PADDING}
            compactType="vertical"
            preventCollision={false}
            onBreakpointChange={handleBreakpointChange}
            onLayoutChange={handleLayoutChangeDebounced}
            isDraggable={!isMobile}
            isResizable={!isMobile}
            resizeHandles={['se', 'sw']}
            draggableHandle=".grid-drag-handle"
            useCSSTransforms={true}
          >
            {gridLayout.map((layoutItem) => {
              const elemInfo = elementMap.get(layoutItem.i);
              if (!elemInfo) return null;

              if (elemInfo.type === 'row') {
                const rowEl = elemInfo.data as RowElement;
                return (
                  <div key={layoutItem.i} className="dashboard-grid-item dashboard-row-item">
                    <RowElementCard
                      row={rowEl}
                      onToggle={() => handleToggleRow(rowEl.id)}
                      onRename={(newTitle) => handleRenameRow(rowEl.id, newTitle)}
                      onDelete={() => handleDeleteRow(rowEl.id, rowEl.title)}
                    />
                  </div>
                );
              } else {
                const panelEl = elemInfo.data as PanelElement;
                return (
                  <div key={layoutItem.i} className="dashboard-grid-item">
                    <PanelCard
                      panel={panelEl.data}
                      onEdit={() => handleEditPanel(panelEl.id)}
                      onDelete={() => {
                        setConfirmDialog({
                          isOpen: true,
                          title: t('metrics.deletePanel', 'Delete Panel'),
                          message: t('metrics.confirmDeletePanel', 'Are you sure you want to delete this panel?'),
                          onConfirm: () => {
                            deleteElement(dashboardId, panelEl.id);
                            setHasUnsavedChanges(true);
                            setConfirmDialog((prev) => ({ ...prev, isOpen: false }));
                          },
                        });
                      }}
                      onDuplicate={() => handleDuplicatePanel(panelEl.id)}
                      onRename={(newTitle) => handleRenamePanel(panelEl.id, newTitle)}
                      isDraggable={!isMobile}
                      queries={panelsData.get(panelEl.id)?.queries}
                      batchResults={panelsData.get(panelEl.id)?.batchResults}
                      config={panelsData.get(panelEl.id)?.config}
                      timeRangeValue={timeRangeValue}
                      isLoading={panelsData.get(panelEl.id)?.isLoading}
                      getMetricDisplayName={getMetricDisplayName}
                      onZoom={handleZoom}
                    />
                  </div>
                );
              }
            })}
          </ResponsiveGrid>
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
          variant="danger"
        />
    </div>
  );
}
