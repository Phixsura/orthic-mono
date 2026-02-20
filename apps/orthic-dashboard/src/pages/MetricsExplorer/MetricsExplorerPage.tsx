/**
 * Metrics Explorer Page
 *
 * Grafana-style panel editor for creating and editing metric visualizations.
 * Supports both standalone mode and integration with custom dashboards.
 *
 * URL Parameters (when editing dashboard panels):
 * - dashboardId: The dashboard to add/edit panel in
 * - panelId: The panel to edit (if editing existing panel)
 * - projectId: The project containing the dashboard
 */

import { useState, useMemo, useRef, useEffect, useCallback } from 'react';
import { useTranslation } from 'react-i18next';
import { useNavigate, useSearchParams } from 'react-router-dom';
import { useQuery } from '@tanstack/react-query';
import {
  ArrowLeft,
  ChevronDown,
  RefreshCw,
  Play,
  Save,
  Settings2,
  Plus,
  Bell,
  TrendingUp,
} from 'lucide-react';

import { metricsApi } from '@/api/metrics';
import { useMetricsRegistry, groupMetricsByCategory } from '@/hooks/useMetricsRegistry';
import { TimeRangePicker, timeRangeValueToDateRange, getBucketSizeFromTimeRange } from '@/components/TimeRangePicker';
import type { TimeRangeValue } from '@/components/TimeRangePicker';
import type { PanelConfig, QueryBuilderTab, Query } from '@/types/metricsExplorer';
import type { Panel, PanelType, TimeSeriesOptions, PieOptions, TableOptions } from '@/types/dashboard';
import { useDashboardStore, selectDashboardById } from '@/stores/dashboard';

import { VISUALIZATION_OPTIONS, DEFAULT_TIME_RANGE } from './constants';
import { createDefaultQuery, convertFiltersToBackendFormat } from './utils/queryUtils';
import { getEffectiveStep } from './utils/timeUtils';
import { useQueryManagement } from './hooks';
import { QueryCard, UPlotChartWrapper, PanelOptionsSidebar } from './components';

/**
 * Convert a Panel from the dashboard store to a PanelConfig for the explorer
 */
function panelToPanelConfig(panel: Panel): PanelConfig {
  // Convert panel queries to explorer queries
  const queries: Query[] = panel.queries?.map((q, index) => ({
    id: q.id,
    refId: String.fromCharCode(65 + index), // A, B, C, ...
    mode: 'builder' as const,
    metric: q.metric,
    filters: Object.entries(q.filters ?? {}).map(([key, value]) => ({
      id: `filter-${key}-${index}`,
      label: key,
      operator: '=' as const,
      value: Array.isArray(value) ? value[0] : value,
    })),
    groupBy: q.groupBy ?? [],
    operations: [],
    minInterval: 'auto',
    queryType: 'range' as const,
    promql: '',
    visible: true,
    collapsed: false,
    legendFormat: q.legend ?? '',
  })) ?? [createDefaultQuery('A')];

  // Map panel type to visualization
  const vizMap: Record<PanelType, PanelConfig['visualization']> = {
    timeseries: 'line',
    stat: 'stat',
    gauge: 'gauge',
    pie: 'pie',
    table: 'table',
    text: 'table', // Fallback
  };

  // Extract options based on panel type
  let fillOpacity = 10;
  let lineWidth = 2;
  let legendVisible = true;
  let legendPosition: 'bottom' | 'right' = 'bottom';
  let legendMode: 'list' | 'table' = 'list';
  let legendValues = {
    min: false,
    max: false,
    avg: false,
    current: false,
    total: false,
  };

  if (panel.options.type === 'timeseries') {
    const opts = panel.options.options as TimeSeriesOptions;
    fillOpacity = Math.round((opts.fill ?? 0.1) * 100);
    lineWidth = opts.lineWidth ?? 2;
    legendVisible = opts.showLegend ?? true;
    legendPosition = opts.legendPosition ?? 'bottom';
    legendMode = opts.legendMode ?? 'list';
    if (opts.legendValues) {
      legendValues = {
        min: opts.legendValues.min ?? false,
        max: opts.legendValues.max ?? false,
        avg: opts.legendValues.avg ?? false,
        current: opts.legendValues.current ?? false,
        total: opts.legendValues.total ?? false,
      };
    }
  } else if (panel.options.type === 'pie') {
    const opts = panel.options.options as PieOptions;
    legendVisible = opts.showLegend ?? true;
    legendPosition = opts.legendPosition ?? 'bottom';
    legendMode = opts.legendMode ?? 'list';
    if (opts.legendValues) {
      legendValues = {
        min: opts.legendValues.min ?? false,
        max: opts.legendValues.max ?? false,
        avg: opts.legendValues.avg ?? false,
        current: opts.legendValues.current ?? false,
        total: opts.legendValues.total ?? false,
      };
    }
  } else if (panel.options.type === 'table') {
    const opts = panel.options.options as TableOptions;
    legendVisible = opts.showLegend ?? true;
    legendPosition = opts.legendPosition ?? 'bottom';
    legendMode = opts.legendMode ?? 'list';
    if (opts.legendValues) {
      legendValues = {
        min: opts.legendValues.min ?? false,
        max: opts.legendValues.max ?? false,
        avg: opts.legendValues.avg ?? false,
        current: opts.legendValues.current ?? false,
        total: opts.legendValues.total ?? false,
      };
    }
  }

  return {
    title: panel.title,
    description: panel.description ?? '',
    queries,
    visualization: vizMap[panel.type] ?? 'line',
    legendVisible,
    legendPosition,
    legendMode,
    legendValues,
    tooltipMode: 'single',
    fillOpacity,
    lineWidth,
    pointSize: 4,
    gradientFill: true,
    axis: {
      showX: true,
      showY: true,
      yAxisLabel: '',
      yAxisUnit: 'short',
      yAxisMin: '',
      yAxisMax: '',
      yAxisDecimals: 'auto',
      yAxisScale: 'linear',
    },
  };
}

/**
 * Convert PanelConfig from explorer to Panel for dashboard store
 */
function panelConfigToPanel(config: PanelConfig, existingPanel?: Panel): Panel {
  const vizMap: Record<PanelConfig['visualization'], PanelType> = {
    line: 'timeseries',
    bar: 'timeseries',
    stat: 'stat',
    gauge: 'gauge',
    pie: 'pie',
    table: 'table',
  };

  const panelType = vizMap[config.visualization] ?? 'timeseries';

  // Convert explorer queries to panel queries
  const queries = config.queries.map((q) => ({
    id: q.id,
    metric: q.metric,
    aggregation: 'sum' as const,
    filters: q.filters.reduce((acc, f) => {
      acc[f.label] = f.value;
      return acc;
    }, {} as Record<string, string>),
    groupBy: q.groupBy,
    legend: q.legendFormat || undefined,
  }));

  return {
    id: existingPanel?.id ?? `panel-${Date.now()}-${Math.random().toString(36).slice(2, 9)}`,
    title: config.title,
    description: config.description || undefined,
    type: panelType,
    gridPos: existingPanel?.gridPos ?? { x: 0, y: 0, w: 12, h: 6 }, // Default position, addPanelElement may recalculate
    queries,
    options: {
      type: panelType,
      options: panelType === 'timeseries'
        ? {
            style: config.visualization === 'bar' ? 'bars' : (config.fillOpacity > 0 ? 'area' : 'line'),
            showLegend: config.legendVisible,
            legendPosition: config.legendPosition,
            legendMode: config.legendMode,
            legendValues: config.legendValues,
            stacked: false,
            fill: config.fillOpacity / 100,
            lineWidth: config.lineWidth,
            pointSize: config.pointSize,
            yAxisLabel: config.axis.yAxisLabel,
            yAxisUnit: config.axis.yAxisUnit,
          } as TimeSeriesOptions
        : panelType === 'stat'
          ? { colorMode: 'value', graphMode: 'area', textMode: 'auto' }
          : panelType === 'gauge'
            ? { min: 0, max: 100, thresholds: [{ value: 0, color: '#00ff00' }] }
            : panelType === 'pie'
              ? {
                  showLegend: config.legendVisible,
                  legendPosition: config.legendPosition,
                  legendMode: config.legendMode,
                  legendValues: config.legendValues,
                  showLabels: true,
                  donut: false,
                }
              : panelType === 'table'
                ? {
                    showLegend: config.legendVisible,
                    legendPosition: config.legendPosition,
                    legendMode: config.legendMode,
                    legendValues: config.legendValues,
                  }
                : { content: '', mode: 'markdown' },
    } as Panel['options'],
  };
}

export function MetricsExplorerPage() {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const [searchParams] = useSearchParams();

  // URL parameters for dashboard integration
  const dashboardId = searchParams.get('dashboardId');
  const panelId = searchParams.get('panelId');
  const projectId = searchParams.get('projectId');

  // Dashboard store
  const dashboard = useDashboardStore(selectDashboardById(dashboardId ?? ''));
  const { addPanelElement, updatePanelElement, getElementIndex, saveDashboard } = useDashboardStore();

  // Check if we're in dashboard edit mode
  const isDashboardMode = Boolean(dashboardId);
  const isEditingExistingPanel = Boolean(dashboardId && panelId);

  // Selected row for adding new panel
  const [selectedRowId, setSelectedRowId] = useState<string | null>(null);

  // Find existing panel if editing
  const existingPanel = useMemo(() => {
    if (!dashboard || !panelId || !('elements' in dashboard)) return undefined;
    const panelElement = dashboard.elements.find((el) => el.type === 'panel' && el.id === panelId);
    return panelElement?.type === 'panel' ? panelElement.data : undefined;
  }, [dashboard, panelId]);

  // Get available rows for dropdown
  const availableRows = useMemo(() => {
    if (!dashboard || !('elements' in dashboard)) return [];
    return dashboard.elements.filter((el) => el.type === 'row');
  }, [dashboard]);

  // Time range state (Grafana-style)
  const [timeRangeValue, setTimeRangeValue] = useState<TimeRangeValue>(DEFAULT_TIME_RANGE);

  // Panel configuration - now with queries array
  const [panelConfig, setPanelConfig] = useState<PanelConfig>(() => {
    // If editing existing panel, load its config
    if (existingPanel) {
      return panelToPanelConfig(existingPanel);
    }
    // Otherwise use defaults
    return {
      title: 'Panel Title',
      description: '',
      queries: [createDefaultQuery('A')], // Start with one query
      visualization: 'line',
      legendVisible: true,
      legendPosition: 'bottom',
      legendMode: 'list',
      legendValues: {
        min: false,
        max: false,
        avg: false,
        current: false,
        total: false,
      },
      tooltipMode: 'single',
      fillOpacity: 10,
      lineWidth: 2,
      pointSize: 4,
      gradientFill: true,
      axis: {
        showX: true,
        showY: true,
        yAxisLabel: '',
        yAxisUnit: 'short',
        yAxisMin: '',
        yAxisMax: '',
        yAxisDecimals: 'auto',
        yAxisScale: 'linear',
      },
    };
  });

  // Update panel config when existingPanel changes (e.g., on initial load)
  useEffect(() => {
    if (existingPanel) {
      setPanelConfig(panelToPanelConfig(existingPanel));
    }
  }, [existingPanel]);

  // Debug: Log key parameters
  useEffect(() => {
    console.log('[MetricsExplorer] Component mounted/updated', {
      dashboardId,
      panelId,
      projectId,
      isDashboardMode,
      hasDashboard: !!dashboard,
      hasElements: dashboard && 'elements' in dashboard,
      elementsCount: dashboard && 'elements' in dashboard ? dashboard.elements.length : 0,
    });
  }, [dashboardId, panelId, projectId, isDashboardMode, dashboard]);

  // UI state
  const [sidebarVisible, setSidebarVisible] = useState(true);
  const [activeQueryTab, setActiveQueryTab] = useState<QueryBuilderTab>('query');
  const [showVisualizationMenu, setShowVisualizationMenu] = useState(false);
  const visualizationMenuRef = useRef<HTMLDivElement>(null);

  // Query management hook
  const {
    queries,
    visibleQueries,
    addQuery,
    updateQuery,
    removeQuery,
    duplicateQuery,
    toggleQueryVisibility,
    toggleQueryCollapse,
  } = useQueryManagement(panelConfig, setPanelConfig);

  // Close visualization menu when clicking outside
  useEffect(() => {
    function handleClickOutside(event: MouseEvent) {
      if (visualizationMenuRef.current && !visualizationMenuRef.current.contains(event.target as Node)) {
        setShowVisualizationMenu(false);
      }
    }
    document.addEventListener('mousedown', handleClickOutside);
    return () => document.removeEventListener('mousedown', handleClickOutside);
  }, []);

  // Fetch metrics registry
  const { data: registryData } = useMetricsRegistry();

  const metricsByCategory = useMemo(() => {
    if (!registryData?.metrics) return null;
    return groupMetricsByCategory(registryData.metrics);
  }, [registryData]);

  // Date range and bucket size computed from TimeRangeValue
  const dateRange = useMemo(() => timeRangeValueToDateRange(timeRangeValue), [timeRangeValue]);
  const bucketSize = useMemo(() => getBucketSizeFromTimeRange(timeRangeValue), [timeRangeValue]);

  // Handle zoom from chart - update time range to absolute (precise to seconds)
  const handleZoom = (startTs: number, endTs: number) => {
    const startDate = new Date(startTs * 1000);
    const endDate = new Date(endTs * 1000);
    setTimeRangeValue({
      type: 'absolute',
      from: startDate.toISOString().slice(0, 19), // YYYY-MM-DDTHH:mm:ss
      to: endDate.toISOString().slice(0, 19), // YYYY-MM-DDTHH:mm:ss
    });
  };

  // Available labels for filters
  const { data: availableLabels } = useQuery({
    queryKey: ['metrics-labels', dateRange.start_date, dateRange.end_date],
    queryFn: () => metricsApi.listLabels({ start: dateRange.start_date, end: dateRange.end_date }),
  });
  const labels = availableLabels ?? ['provider', 'model', 'route_id', 'api_key_id', 'status'];

  // Calculate effective step for a query based on minInterval
  const getQueryEffectiveStep = (minInterval: string): string => {
    return getEffectiveStep(minInterval, bucketSize);
  };

  // Batch fetch chart data for all visible queries (supports both builder and code mode)
  const {
    data: batchQueryResults,
    isLoading: chartLoading,
    refetch,
  } = useQuery({
    queryKey: [
      'explorer-batch',
      timeRangeValue,
      bucketSize,
      visibleQueries.map((q) => ({
        id: q.id,
        mode: q.mode,
        metric: q.mode === 'builder' ? q.metric : undefined,
        groupBy: q.mode === 'builder' ? q.groupBy : undefined,
        filters: q.mode === 'builder' ? q.filters : undefined,
        promql: q.mode === 'code' ? q.promql : undefined,
        minInterval: q.minInterval,
        queryType: q.queryType,
      })),
    ],
    queryFn: async () => {
      if (visibleQueries.length === 0) return { results: [] };

      // Separate builder and code mode queries, and filter by queryType
      const builderRangeQueries = visibleQueries.filter((q) => q.mode === 'builder' && q.queryType === 'range');
      const builderInstantQueries = visibleQueries.filter((q) => q.mode === 'builder' && q.queryType === 'instant');
      const codeRangeQueries = visibleQueries.filter((q) => q.mode === 'code' && q.promql.trim() && q.queryType === 'range');
      const codeInstantQueries = visibleQueries.filter(
        (q) => q.mode === 'code' && q.promql.trim() && q.queryType === 'instant'
      );

      const results: Array<{
        id: string;
        response?: {
          series?: Array<{ labels: Record<string, string>; values: [number, number][] }>;
          result?: Array<{ labels: Record<string, string>; value: number }>;
        };
        error?: string;
      }> = [];

      // Execute builder mode range queries via batch API
      if (builderRangeQueries.length > 0) {
        const batchQueries = builderRangeQueries.map((q) => {
          const filters = convertFiltersToBackendFormat(q.filters);
          return {
            id: q.id,
            query: {
              metric: q.metric,
              aggregation: 'sum' as const,
              group_by: q.groupBy.length > 0 ? q.groupBy : undefined,
              filters,
              time_range: { start: dateRange.start_date, end: dateRange.end_date },
              step: getQueryEffectiveStep(q.minInterval),
            },
          };
        });

        const batchResult = await metricsApi.batchQuery({ queries: batchQueries });
        results.push(...batchResult.results.map(r => ({
          id: r.id,
          response: r.response ? { series: r.response.series ?? undefined, result: r.response.result ?? undefined } : undefined,
          error: r.error ?? undefined,
        })));
      }

      // Execute builder mode instant queries via single query API
      for (const q of builderInstantQueries) {
        try {
          const filters = convertFiltersToBackendFormat(q.filters);
          const response = await metricsApi.query({
            metric: q.metric,
            aggregation: 'sum' as const,
            group_by: q.groupBy.length > 0 ? q.groupBy : undefined,
            filters,
            time_range: { start: dateRange.end_date, end: dateRange.end_date },
          });
          results.push({ id: q.id, response: { series: response.series ?? undefined, result: response.result ?? undefined } });
        } catch (err) {
          results.push({ id: q.id, error: err instanceof Error ? err.message : 'Query failed' });
        }
      }

      // Execute code mode range queries via PromQL API
      for (const q of codeRangeQueries) {
        try {
          const response = await metricsApi.queryPromQL({
            query: q.promql,
            time_range: { start: dateRange.start_date, end: dateRange.end_date },
            step: getQueryEffectiveStep(q.minInterval),
          });
          results.push({ id: q.id, response: { series: response.series ?? undefined, result: response.result ?? undefined } });
        } catch (err) {
          results.push({ id: q.id, error: err instanceof Error ? err.message : 'Query failed' });
        }
      }

      // Execute code mode instant queries via PromQL API (without step)
      for (const q of codeInstantQueries) {
        try {
          const response = await metricsApi.queryPromQL({
            query: q.promql,
            time_range: { start: dateRange.end_date, end: dateRange.end_date },
          });
          results.push({ id: q.id, response: { series: response.series ?? undefined, result: response.result ?? undefined } });
        } catch (err) {
          results.push({ id: q.id, error: err instanceof Error ? err.message : 'Query failed' });
        }
      }

      return { results };
    },
    enabled: visibleQueries.length > 0,
  });

  // Get display names for metrics
  const getMetricDisplayName = (metricName: string) => {
    if (!registryData?.metrics) return undefined;
    const metricInfo = registryData.metrics.find((m) => m.name === metricName);
    return metricInfo?.display_name;
  };

  const updatePanelConfig = useCallback((changes: Partial<PanelConfig>) => {
    setPanelConfig((prev) => ({ ...prev, ...changes }));
  }, []);

  // Get the back URL based on mode
  const getBackUrl = useCallback(() => {
    if (isDashboardMode && projectId && dashboardId) {
      return `/metrics/custom/${projectId}/${dashboardId}`;
    }
    return '/metrics';
  }, [isDashboardMode, projectId, dashboardId]);

  const handleSave = useCallback(async () => {
    console.log('[handleSave] Starting save', {
      isDashboardMode,
      dashboardId,
      hasDashboard: !!dashboard,
      hasElements: dashboard && 'elements' in dashboard,
      panelConfig,
    });

    if (isDashboardMode && dashboardId && dashboard && 'elements' in dashboard) {
      // Convert PanelConfig to Panel and save to dashboard
      const panel = panelConfigToPanel(panelConfig, existingPanel);

      console.log('[handleSave] Panel created', {
        panelId: panel.id,
        isEditing: isEditingExistingPanel,
        selectedRowId,
      });

      if (isEditingExistingPanel && panelId) {
        // Update existing panel
        console.log('[handleSave] Updating existing panel', panelId);
        updatePanelElement(dashboardId, panelId, panel);
      } else {
        // Add new panel
        let insertIndex: number | undefined;

        // If a row is selected, insert panel right after the row
        if (selectedRowId) {
          const rowIndex = getElementIndex(dashboardId, selectedRowId);
          console.log('[handleSave] Row selected', { selectedRowId, rowIndex });
          if (rowIndex !== -1) {
            insertIndex = rowIndex + 1;
          }
        }

        console.log('[handleSave] Adding new panel at index', insertIndex);
        addPanelElement(dashboardId, panel, insertIndex);
      }

      // CRITICAL: Save dashboard to ensure changes are persisted before navigation
      // This prevents fetchDashboard from overwriting local changes
      console.log('[handleSave] Saving dashboard to backend before navigation');
      try {
        await saveDashboard(dashboardId);
        console.log('[handleSave] Dashboard saved successfully');
      } catch (error) {
        console.error('[handleSave] Failed to save dashboard:', error);
        // Continue navigation even if save fails - user can save manually later
      }

      // Navigate back to dashboard
      console.log('[handleSave] Navigating back to', getBackUrl());
      navigate(getBackUrl());
    } else {
      console.log('[handleSave] Not in dashboard mode or dashboard not loaded');
      // Standalone mode - just log for now
      console.log('Saving panel:', panelConfig);
      navigate('/metrics');
    }
  }, [isDashboardMode, dashboardId, dashboard, panelConfig, existingPanel, isEditingExistingPanel, panelId, selectedRowId, updatePanelElement, addPanelElement, getElementIndex, navigate, getBackUrl]);

  const handleDiscard = useCallback(() => {
    navigate(getBackUrl());
  }, [navigate, getBackUrl]);

  return (
    <div className="h-screen flex flex-col bg-slate-50 text-slate-900">
      {/* Top Toolbar */}
      <div className="flex items-center justify-between px-4 py-2 bg-white border-b border-slate-200 shadow-sm">
        <div className="flex items-center gap-4">
          <button onClick={handleDiscard} className="flex items-center gap-2 text-slate-500 hover:text-slate-700">
            <ArrowLeft className="w-4 h-4" />
            <span className="text-sm">{t('common.back', 'Back')}</span>
          </button>
          <span className="text-slate-300">|</span>
          <span className="text-sm font-medium text-slate-700">{t('metrics.editPanel', 'Edit panel')}</span>
        </div>

        <div className="flex items-center gap-3">
          {/* Visualization type dropdown - Grafana style */}
          <div className="relative" ref={visualizationMenuRef}>
            <button
              onClick={() => setShowVisualizationMenu(!showVisualizationMenu)}
              className="flex items-center gap-2 px-3 py-1.5 bg-white border border-slate-300 rounded text-sm text-slate-700 hover:bg-slate-50 hover:border-slate-400 transition-colors"
            >
              {(() => {
                const currentOption = VISUALIZATION_OPTIONS.find((opt) => opt.value === panelConfig.visualization);
                const Icon = currentOption?.icon || VISUALIZATION_OPTIONS[0].icon;
                return (
                  <>
                    <Icon className="w-4 h-4" />
                    <span>{currentOption?.label || 'Time series'}</span>
                  </>
                );
              })()}
              <ChevronDown
                className={`w-4 h-4 text-slate-400 transition-transform ${showVisualizationMenu ? 'rotate-180' : ''}`}
              />
            </button>

            {showVisualizationMenu && (
              <div className="absolute top-full left-0 mt-1 w-48 bg-white border border-slate-200 rounded-lg shadow-lg z-50 py-1 overflow-hidden">
                {VISUALIZATION_OPTIONS.map((option) => {
                  const Icon = option.icon;
                  const isSelected = panelConfig.visualization === option.value;
                  return (
                    <button
                      key={option.value}
                      onClick={() => {
                        updatePanelConfig({ visualization: option.value });
                        setShowVisualizationMenu(false);
                      }}
                      className={`w-full flex items-center gap-3 px-3 py-2 text-sm transition-colors ${
                        isSelected ? 'bg-primary-50 text-primary-600' : 'text-slate-700 hover:bg-slate-50'
                      }`}
                    >
                      <Icon className="w-4 h-4" />
                      <span>{option.label}</span>
                      {isSelected && <span className="ml-auto text-primary-500">✓</span>}
                    </button>
                  );
                })}
              </div>
            )}
          </div>

          {/* Row selector - only show when adding new panel (not editing) in dashboard mode */}
          {isDashboardMode && !isEditingExistingPanel && availableRows.length > 0 && (
            <>
              <span className="text-slate-300">|</span>
              <div className="flex items-center gap-2">
                <label className="text-xs text-slate-500">{t('metrics.addToRow', 'Add to row')}:</label>
                <select
                  value={selectedRowId ?? ''}
                  onChange={(e) => setSelectedRowId(e.target.value || null)}
                  className="px-2 py-1 text-sm bg-white border border-slate-300 rounded text-slate-700 hover:bg-slate-50 focus:outline-none focus:ring-1 focus:ring-primary-500"
                >
                  <option value="">{t('metrics.topLevel', 'Top level')}</option>
                  {availableRows.map((row) => (
                    <option key={row.id} value={row.id}>
                      {row.type === 'row' ? row.title : 'Row'}
                    </option>
                  ))}
                </select>
              </div>
            </>
          )}

          {/* Time range selector - Grafana style */}
          <TimeRangePicker value={timeRangeValue} onChange={setTimeRangeValue} />

          {/* Refresh button */}
          <button onClick={() => refetch()} className="p-1.5 text-slate-500 hover:text-slate-700 bg-slate-100 hover:bg-slate-200 rounded">
            <RefreshCw className={`w-4 h-4 ${chartLoading ? 'animate-spin' : ''}`} />
          </button>

          {/* Run query button */}
          <button
            onClick={() => refetch()}
            className="flex items-center gap-2 px-4 py-1.5 bg-primary-500 text-white rounded text-sm font-medium hover:bg-primary-600"
          >
            <Play className="w-4 h-4" />
            {t('metrics.runQuery', 'Run query')}
          </button>

          <span className="text-slate-300">|</span>

          {/* Discard / Save buttons */}
          <button onClick={handleDiscard} className="px-3 py-1.5 text-sm text-slate-500 hover:text-slate-700">
            {t('common.discard', 'Discard')}
          </button>
          <button
            onClick={handleSave}
            className="flex items-center gap-2 px-4 py-1.5 bg-success-500 text-white rounded text-sm font-medium hover:bg-success-600"
          >
            <Save className="w-4 h-4" />
            {t('common.save', 'Save')}
          </button>

          {/* Toggle sidebar */}
          <button
            onClick={() => setSidebarVisible(!sidebarVisible)}
            className={`p-1.5 rounded ${sidebarVisible ? 'bg-primary-100 text-primary-600' : 'bg-slate-100 text-slate-500 hover:bg-slate-200'}`}
          >
            <Settings2 className="w-4 h-4" />
          </button>
        </div>
      </div>

      {/* Main Content */}
      <div className="flex-1 flex overflow-hidden">
        {/* Left: Chart + Query Builder */}
        <div className="flex-1 flex flex-col overflow-hidden">
          {/* Chart Preview Area - Flexible height with minimum */}
          <div className="flex-1 min-h-[300px] p-4">
            <div className="h-full bg-white rounded-lg border border-slate-200 shadow-sm p-4 flex flex-col overflow-hidden">
              <h3 className="text-sm font-medium text-slate-700 mb-2 flex-shrink-0">{panelConfig.title}</h3>
              {/* Chart container - uses calc to leave space for legend at bottom */}
              <div className="flex-1 min-h-0 relative">
                {chartLoading ? (
                  <div className="h-full flex items-center justify-center text-slate-400">
                    <RefreshCw className="w-6 h-6 animate-spin" />
                  </div>
                ) : (
                  <UPlotChartWrapper
                    queries={visibleQueries}
                    batchResults={batchQueryResults}
                    getMetricDisplayName={getMetricDisplayName}
                    config={panelConfig}
                    timeRangeValue={timeRangeValue}
                    onZoom={handleZoom}
                  />
                )}
              </div>
            </div>
          </div>

          {/* Query Builder - Bottom - Flexible height with scroll */}
          <div className="bg-white border-t border-slate-200 min-h-[280px] max-h-[45%] flex flex-col shadow-sm">
            {/* Tabs - Grafana style: Query, Transform data, Alert */}
            <div className="flex items-center gap-1 px-4 py-2 border-b border-slate-200 flex-shrink-0">
              <button
                onClick={() => setActiveQueryTab('query')}
                className={`flex items-center gap-2 px-3 py-2 text-sm font-medium rounded-t transition-colors ${
                  activeQueryTab === 'query'
                    ? 'text-primary-600 bg-primary-50 border-b-2 border-primary-500 -mb-[2px]'
                    : 'text-slate-500 hover:text-slate-700 hover:bg-slate-50'
                }`}
              >
                {t('metrics.query', 'Query')}
                <span className="px-1.5 py-0.5 bg-slate-100 text-slate-600 rounded text-xs">{queries.length}</span>
              </button>
              <button
                onClick={() => setActiveQueryTab('transform')}
                className={`flex items-center gap-2 px-3 py-2 text-sm font-medium rounded-t transition-colors ${
                  activeQueryTab === 'transform'
                    ? 'text-primary-600 bg-primary-50 border-b-2 border-primary-500 -mb-[2px]'
                    : 'text-slate-500 hover:text-slate-700 hover:bg-slate-50'
                }`}
              >
                {t('metrics.transformData', 'Transform data')}
                <span className="px-1.5 py-0.5 bg-slate-100 text-slate-600 rounded text-xs">0</span>
              </button>
              <button
                onClick={() => setActiveQueryTab('alert')}
                className={`flex items-center gap-2 px-3 py-2 text-sm font-medium rounded-t transition-colors ${
                  activeQueryTab === 'alert'
                    ? 'text-primary-600 bg-primary-50 border-b-2 border-primary-500 -mb-[2px]'
                    : 'text-slate-500 hover:text-slate-700 hover:bg-slate-50'
                }`}
              >
                <Bell className="w-4 h-4" />
                {t('metrics.alert', 'Alert')}
              </button>
            </div>

            {/* Tab Content */}
            {activeQueryTab === 'query' && (
              <div className="flex-1 p-4 space-y-3 overflow-y-auto bg-slate-50">
                {/* Query Cards - Grafana style multi-query support */}
                {queries.map((query) => (
                  <QueryCard
                    key={query.id}
                    query={query}
                    metricsByCategory={metricsByCategory}
                    registryData={registryData}
                    availableLabels={labels}
                    dateRange={{ start: dateRange.start_date, end: dateRange.end_date }}
                    onUpdate={(updates) => updateQuery(query.id, updates)}
                    onRemove={() => removeQuery(query.id)}
                    onDuplicate={() => duplicateQuery(query.id)}
                    onToggleVisibility={() => toggleQueryVisibility(query.id)}
                    onToggleCollapse={() => toggleQueryCollapse(query.id)}
                    canRemove={queries.length > 1}
                  />
                ))}

                {/* Add Query Button */}
                <button
                  onClick={addQuery}
                  className="flex items-center gap-2 px-3 py-2 w-full bg-white border border-dashed border-slate-300 rounded-lg text-sm text-slate-500 hover:text-slate-700 hover:bg-slate-50 hover:border-slate-400 transition-colors"
                >
                  <Plus className="w-4 h-4" />
                  {t('metrics.addQuery', 'Add query')}
                </button>
              </div>
            )}

            {/* Transform Data Tab Content */}
            {activeQueryTab === 'transform' && (
              <div className="flex-1 p-4 overflow-y-auto bg-slate-50">
                <div className="flex flex-col items-center justify-center py-8 text-slate-500">
                  <TrendingUp className="w-12 h-12 mb-4 text-slate-400" />
                  <h3 className="text-lg font-medium text-slate-700 mb-2">{t('metrics.transformData', 'Transform data')}</h3>
                  <p className="text-sm text-center max-w-md mb-4 text-slate-500">
                    {t(
                      'metrics.transformDescription',
                      'Add transformations to manipulate query results. Combine, calculate, and reshape your data.'
                    )}
                  </p>
                  <button className="flex items-center gap-2 px-4 py-2 bg-primary-500 text-white rounded text-sm hover:bg-primary-600">
                    <Plus className="w-4 h-4" />
                    {t('metrics.addTransformation', 'Add transformation')}
                  </button>
                </div>
              </div>
            )}

            {/* Alert Tab Content */}
            {activeQueryTab === 'alert' && (
              <div className="flex-1 p-4 overflow-y-auto bg-slate-50">
                <div className="flex flex-col items-center justify-center py-8 text-slate-500">
                  <Bell className="w-12 h-12 mb-4 text-slate-400" />
                  <h3 className="text-lg font-medium text-slate-700 mb-2">{t('metrics.createAlert', 'Create alert rule')}</h3>
                  <p className="text-sm text-center max-w-md mb-4 text-slate-500">
                    {t(
                      'metrics.alertDescription',
                      'Set up alerting rules based on your query. Get notified when metrics cross thresholds.'
                    )}
                  </p>
                  <button className="flex items-center gap-2 px-4 py-2 bg-primary-500 text-white rounded text-sm hover:bg-primary-600">
                    <Plus className="w-4 h-4" />
                    {t('metrics.newAlertRule', 'New alert rule')}
                  </button>
                </div>
              </div>
            )}
          </div>
        </div>

        {/* Right Sidebar - Panel Options */}
        {sidebarVisible && <PanelOptionsSidebar config={panelConfig} onConfigChange={updatePanelConfig} />}
      </div>
    </div>
  );
}

export default MetricsExplorerPage;
