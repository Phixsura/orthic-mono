/**
 * BuiltInPanelGrid - Read-only Grid Renderer for Built-in Dashboard Panels
 *
 * Renders panels from builtinPanels.ts using CSS Grid for read-only display.
 * Features:
 * - 24-column CSS Grid layout (matching Grafana)
 * - Uses standard PanelCard component for consistent styling
 * - Uses useDashboardPanelsData hook for data fetching
 * - Clone individual panel support
 * - Uses global filter context for data fetching
 */

import { useMemo, useCallback } from 'react';
import type { Panel } from '@/types/dashboard';
import { useDashboardFilters } from '@/contexts/DashboardFilterContext';
import { useDashboardPanelsData, type GlobalMetricsFilters } from '@/hooks/useDashboardPanelsData';
import { GRID_COLUMNS, GRID_ROW_HEIGHT, GRID_MARGIN } from '@/types/dashboard';
import type { TimeRangeValue } from '@/components/TimeRangePicker';
import { PanelCard } from './PanelCard';

// ==================== Types ====================

interface BuiltInPanelGridProps {
  panels: Panel[];
  onClonePanel?: (panel: Panel) => void;
  /** Dashboard ID for keying */
  dashboardId: string;
}

// ==================== Helper: Convert filter context time to TimeRangeValue ====================

function filterTimeToTimeRangeValue(
  preset: string,
  customRange?: { start: Date; end: Date }
): TimeRangeValue {
  if (preset === 'custom' && customRange) {
    return {
      type: 'absolute',
      from: customRange.start.toISOString().slice(0, 16),
      to: customRange.end.toISOString().slice(0, 16),
    };
  }

  // Map preset to relative time range
  const presetMap: Record<string, string> = {
    '15m': 'now-15m',
    '30m': 'now-30m',
    '1h': 'now-1h',
    '3h': 'now-3h',
    '6h': 'now-6h',
    '12h': 'now-12h',
    '24h': 'now-24h',
    '2d': 'now-2d',
    '7d': 'now-7d',
    '30d': 'now-30d',
  };

  const from = presetMap[preset] || `now-${preset}`;
  const labelMap: Record<string, string> = {
    '15m': 'Last 15 minutes',
    '30m': 'Last 30 minutes',
    '1h': 'Last 1 hour',
    '3h': 'Last 3 hours',
    '6h': 'Last 6 hours',
    '12h': 'Last 12 hours',
    '24h': 'Last 24 hours',
    '2d': 'Last 2 days',
    '7d': 'Last 7 days',
    '30d': 'Last 30 days',
  };
  const label = labelMap[preset] || `Last ${preset}`;

  return {
    type: 'relative',
    from,
    to: 'now',
    label,
  };
}

// ==================== Main Grid Component ====================

export function BuiltInPanelGrid({ panels, onClonePanel, dashboardId }: BuiltInPanelGridProps) {
  const { filters, toMetricsFilters } = useDashboardFilters();
  const { timeRangePreset, customTimeRange, refreshInterval } = filters;

  // Calculate row dimensions - use GRID_ROW_HEIGHT directly, gap handles spacing
  const rowHeightPx = GRID_ROW_HEIGHT;
  const columnGap = GRID_MARGIN[0];
  const rowGap = GRID_MARGIN[1];

  // Convert filter context time to TimeRangeValue
  const timeRangeValue = useMemo(
    () => filterTimeToTimeRangeValue(timeRangePreset, customTimeRange),
    [timeRangePreset, customTimeRange]
  );

  // Convert global filters to GlobalMetricsFilters format
  const globalFilters = useMemo((): GlobalMetricsFilters => {
    const metricsFilters = toMetricsFilters();
    return {
      provider: metricsFilters.provider,
      model: metricsFilters.model,
      status: metricsFilters.status as string | undefined,
      route_id: metricsFilters.route_id,
      api_key_id: metricsFilters.api_key_id,
    };
  }, [toMetricsFilters]);

  // Fetch panel data using the standard hook with global filters
  const panelsData = useDashboardPanelsData(panels, timeRangeValue, refreshInterval, globalFilters);

  // Calculate max row from panels for grid height
  const maxRow = Math.max(...panels.map((p) => p.gridPos.y + p.gridPos.h), 0);

  // No-op handlers for read-only panels
  const handleEdit = useCallback(() => {
    // Built-in panels are read-only, edit is a no-op
    // Future: could open a read-only detail view
  }, []);

  const handleDelete = useCallback(() => {
    // Built-in panels cannot be deleted
  }, []);

  return (
    <div className="h-full overflow-auto p-4 bg-slate-50">
      <div
        className="relative"
        style={{
          display: 'grid',
          gridTemplateColumns: `repeat(${GRID_COLUMNS}, 1fr)`,
          gridTemplateRows: `repeat(${maxRow}, ${rowHeightPx}px)`,
          gap: `${rowGap}px ${columnGap}px`,
        }}
      >
        {panels.map((panel) => {
          const panelData = panelsData.get(panel.id);

          return (
            <div
              key={`${dashboardId}-${panel.id}`}
              className="group"
              style={{
                gridColumn: `${panel.gridPos.x + 1} / span ${panel.gridPos.w}`,
                gridRow: `${panel.gridPos.y + 1} / span ${panel.gridPos.h}`,
              }}
            >
              <PanelCard
                panel={panel}
                onEdit={handleEdit}
                onDelete={handleDelete}
                onDuplicate={onClonePanel ? () => onClonePanel(panel) : undefined}
                isDraggable={false}
                isInRow={false}
                readOnly={true}
                queries={panelData?.queries}
                batchResults={panelData?.batchResults}
                config={panelData?.config}
                timeRangeValue={timeRangeValue}
                isLoading={panelData?.isLoading}
              />
            </div>
          );
        })}
      </div>
    </div>
  );
}

export default BuiltInPanelGrid;
