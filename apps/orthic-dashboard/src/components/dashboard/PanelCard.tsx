/**
 * PanelCard - Card component for displaying a dashboard panel
 *
 * Features:
 * - Draggable for panel movement and row assignment
 * - Resizable width (1 or 2 grid units)
 * - Renders actual charts using UPlotChartWrapper (same as MetricsExplorer)
 * - Remove from row support
 */

import { useState, useCallback, useRef } from 'react';
import { useTranslation } from 'react-i18next';
import {
  MoreVertical,
  Pencil,
  Trash2,
  Copy,
  LineChart,
  PieChart,
  Gauge,
  Hash,
  FileText,
  Table,
  GripVertical,
  Maximize2,
  Minimize2,
  ArrowUpFromLine,
} from 'lucide-react';
import { cn } from '@/lib/utils';
import type { Panel, PanelType } from '@/types/dashboard';
import { GRID_ROW_HEIGHT } from '@/types/dashboard';
import type { Query, PanelConfig, BatchQueryResults } from '@/types/metricsExplorer';
import type { TimeRangeValue } from '@/components/TimeRangePicker';
import { UPlotChartWrapper } from '@/pages/MetricsExplorer/components/UPlotChartWrapper';

interface PanelCardProps {
  panel: Panel;
  onEdit: () => void;
  onDelete: () => void;
  onDuplicate?: () => void;
  onResize?: (width: number) => void;
  onRename?: (newTitle: string) => void;
  onRemoveFromRow?: () => void;
  onSwapWithPanel?: (targetPanelId: string) => void;
  isDraggable?: boolean;
  isInRow?: boolean;
  /** Read-only mode for built-in dashboards - hides edit/delete, shows only clone */
  readOnly?: boolean;
  // Data for UPlotChartWrapper
  queries?: Query[];
  batchResults?: BatchQueryResults;
  config?: PanelConfig;
  timeRangeValue?: TimeRangeValue;
  isLoading?: boolean;
  // Metric display name resolver
  getMetricDisplayName?: (metricName: string) => string | undefined;
  // Zoom handler for chart interaction
  onZoom?: (start: number, end: number) => void;
}

// Icon mapping for panel types
const panelTypeIcons: Record<PanelType, React.ElementType> = {
  timeseries: LineChart,
  pie: PieChart,
  gauge: Gauge,
  stat: Hash,
  text: FileText,
  table: Table,
};

const panelTypeLabels: Record<PanelType, string> = {
  timeseries: 'Time Series',
  pie: 'Pie Chart',
  gauge: 'Gauge',
  stat: 'Stat',
  text: 'Text',
  table: 'Table',
};

export function PanelCard({
  panel,
  onEdit,
  onDelete,
  onDuplicate,
  onResize,
  onRename,
  onRemoveFromRow,
  onSwapWithPanel: _onSwapWithPanel,
  isDraggable = true,
  isInRow = false,
  readOnly = false,
  queries,
  batchResults,
  config,
  timeRangeValue,
  isLoading,
  getMetricDisplayName,
  onZoom,
}: PanelCardProps) {
  const { t } = useTranslation();
  const [menuOpen, setMenuOpen] = useState(false);
  const [editingTitle, setEditingTitle] = useState(false);
  const [title, setTitle] = useState(panel.title);
  const clickTimeoutRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const clickCountRef = useRef(0);

  const Icon = panelTypeIcons[panel.type];
  const typeLabel = panelTypeLabels[panel.type];

  // Handle title save
  const handleTitleSave = useCallback(() => {
    if (title.trim() && title !== panel.title && onRename) {
      onRename(title.trim());
    } else {
      setTitle(panel.title);
    }
    setEditingTitle(false);
  }, [title, panel.title, onRename]);

  // Handle double-click to rename
  const handleTitleClick = useCallback((e: React.MouseEvent) => {
    e.stopPropagation();
    if (!onRename) return; // Only enable if onRename is provided

    clickCountRef.current += 1;

    if (clickTimeoutRef.current) {
      clearTimeout(clickTimeoutRef.current);
    }

    if (clickCountRef.current === 2) {
      // Double-click detected
      clickCountRef.current = 0;
      setEditingTitle(true);
    } else {
      // Wait for potential second click
      clickTimeoutRef.current = setTimeout(() => {
        clickCountRef.current = 0;
      }, 300);
    }
  }, [onRename]);

  // Resize handlers - cycle through common widths: 4, 6, 8, 12, 16, 18, 24
  const handleToggleWidth = useCallback(() => {
    if (onResize) {
      const currentWidth = panel.gridPos.w;
      let newWidth: number;

      // Cycle through more granular sizes
      if (currentWidth < 4) {
        newWidth = 4;
      } else if (currentWidth < 6) {
        newWidth = 6;
      } else if (currentWidth < 8) {
        newWidth = 8;
      } else if (currentWidth < 12) {
        newWidth = 12;
      } else if (currentWidth < 16) {
        newWidth = 16;
      } else if (currentWidth < 18) {
        newWidth = 18;
      } else if (currentWidth < 24) {
        newWidth = 24;
      } else {
        newWidth = 4; // Reset to smallest
      }

      onResize(newWidth);
    }
  }, [onResize, panel.gridPos.w]);

  // Show resize icon based on current size
  const canExpand = panel.gridPos.w < 24;

  // Get resize button tooltip
  const getResizeTooltip = () => {
    const w = panel.gridPos.w;
    if (w < 4) return '4 cols';
    if (w < 6) return '6 cols (1/4)';
    if (w < 8) return '8 cols (1/3)';
    if (w < 12) return '12 cols (1/2)';
    if (w < 16) return '16 cols (2/3)';
    if (w < 18) return '18 cols (3/4)';
    if (w < 24) return '24 cols (full)';
    return '4 cols';
  };

  // Default metric display name resolver
  const resolveMetricDisplayName = useCallback(
    (metricName: string) => {
      if (getMetricDisplayName) {
        return getMetricDisplayName(metricName);
      }
      // Fallback: use metric name with prefix removed
      return metricName.replace(/^orthic_gateway_/, '').replace(/_/g, ' ');
    },
    [getMetricDisplayName]
  );

  // Calculate panel height based on gridPos.h (Grafana-style: each unit = 30px)
  // Use actual grid height without forced minimum to match grid layout
  const panelHeight = panel.gridPos.h * GRID_ROW_HEIGHT;

  // Render chart content
  const renderChartContent = () => {
    if (isLoading) {
      return (
        <div className="flex items-center justify-center h-full bg-slate-50/50">
          <div className="flex flex-col items-center gap-3">
            <div className="flex space-x-1.5">
              <div
                className="w-2 h-2 bg-indigo-400 rounded-full animate-bounce"
                style={{ animationDelay: '0ms' }}
              />
              <div
                className="w-2 h-2 bg-indigo-400 rounded-full animate-bounce"
                style={{ animationDelay: '150ms' }}
              />
              <div
                className="w-2 h-2 bg-indigo-400 rounded-full animate-bounce"
                style={{ animationDelay: '300ms' }}
              />
            </div>
            <span className="text-xs text-slate-400">Loading data...</span>
          </div>
        </div>
      );
    }

    // For text panels, show markdown content
    if (panel.type === 'text') {
      const textOptions = panel.options as { type: 'text'; options: { content: string } };
      return (
        <div className="text-sm text-slate-600 line-clamp-4 p-3 leading-relaxed">
          {textOptions.options?.content || ''}
        </div>
      );
    }

    // Use UPlotChartWrapper for data panels if we have the required props
    if (queries && config && timeRangeValue) {
      return (
        <UPlotChartWrapper
          queries={queries}
          batchResults={batchResults}
          getMetricDisplayName={resolveMetricDisplayName}
          config={config}
          timeRangeValue={timeRangeValue}
          onZoom={onZoom}
        />
      );
    }

    // Fallback: show placeholder with elegant design
    return (
      <div className="flex flex-col items-center justify-center h-full bg-gradient-to-br from-slate-50 to-white">
        <div className="w-12 h-12 flex items-center justify-center bg-slate-100 rounded-xl mb-3">
          <Icon className="w-6 h-6 text-slate-400" />
        </div>
        <span className="text-sm font-medium text-slate-500">{typeLabel}</span>
        {panel.queries && panel.queries.length > 0 && (
          <span className="text-xs text-slate-400 mt-1">
            {panel.queries.length} {panel.queries.length === 1 ? 'query' : 'queries'}
          </span>
        )}
      </div>
    );
  };

  return (
    <div
      data-panel-card="true"
      className="group bg-white dark:bg-slate-900 rounded-xl border border-slate-200 dark:border-slate-700 shadow-sm hover:shadow-md hover:border-slate-300 dark:hover:border-slate-600 transition-all duration-200 overflow-hidden flex flex-col"
      style={{ height: `${panelHeight}px` }}
    >
      {/* Panel header - Grafana-style: drag via grid-drag-handle class */}
      <div
        className={cn(
          "panel-drag-handle grid-drag-handle flex items-center justify-between px-2 py-0.5 flex-shrink-0",
          isDraggable && "cursor-grab active:cursor-grabbing"
        )}
      >
        <div className="flex items-center gap-1 min-w-0">
          {/* Drag handle indicator - always visible for accessibility */}
          {isDraggable && (
            <div className="text-slate-400 group-hover:text-slate-600 transition-colors">
              <GripVertical className="w-3 h-3" />
            </div>
          )}
          {editingTitle ? (
            <input
              type="text"
              value={title}
              onChange={(e) => setTitle(e.target.value)}
              onBlur={handleTitleSave}
              onKeyDown={(e) => {
                if (e.key === 'Enter') handleTitleSave();
                if (e.key === 'Escape') {
                  setTitle(panel.title);
                  setEditingTitle(false);
                }
              }}
              onClick={(e) => e.stopPropagation()}
              className="flex-1 px-1.5 py-0.5 text-xs font-medium bg-white dark:bg-slate-800 border border-indigo-300 dark:border-indigo-600 rounded focus:outline-none focus:ring-2 focus:ring-indigo-500/50 focus:border-indigo-500 dark:text-slate-200"
              autoFocus
            />
          ) : (
            <h3
              className={cn(
                "font-medium text-xs text-slate-600 dark:text-slate-300 truncate",
                onRename && "cursor-text select-none hover:text-slate-900 dark:hover:text-white transition-colors"
              )}
              onClick={handleTitleClick}
              title={onRename ? t('metrics.doubleClickToRename', 'Double-click to rename') : undefined}
            >
              {panel.title}
            </h3>
          )}
        </div>
        <div className="relative flex-shrink-0 flex items-center">
          {/* Edit button - hidden in read-only mode */}
          {!readOnly && (
            <button
              onClick={(e) => {
                e.stopPropagation();
                onEdit();
              }}
              className="p-1 text-slate-400 hover:text-slate-700 dark:text-slate-500 dark:hover:text-slate-300 rounded hover:bg-slate-100 dark:hover:bg-slate-700 transition-all focus:outline-none focus:ring-2 focus:ring-indigo-500/50 cursor-pointer"
              title={t('common.edit', 'Edit')}
              aria-label={t('common.edit', 'Edit')}
            >
              <Pencil className="w-3 h-3" />
            </button>
          )}
          {/* Resize button - cycle through sizes */}
          {!readOnly && onResize && (
            <button
              onClick={(e) => {
                e.stopPropagation();
                handleToggleWidth();
              }}
              className="p-1 text-slate-400 hover:text-slate-700 dark:text-slate-500 dark:hover:text-slate-300 rounded hover:bg-slate-100 dark:hover:bg-slate-700 transition-all focus:outline-none focus:ring-2 focus:ring-indigo-500/50 cursor-pointer"
              title={getResizeTooltip()}
              aria-label={t('metrics.resize', 'Resize panel')}
            >
              {canExpand ? <Maximize2 className="w-3 h-3" /> : <Minimize2 className="w-3 h-3" />}
            </button>
          )}
          <button
            onClick={(e) => {
              e.stopPropagation();
              setMenuOpen(!menuOpen);
            }}
            className="p-1 text-slate-400 hover:text-slate-700 dark:text-slate-500 dark:hover:text-slate-300 rounded hover:bg-slate-100 dark:hover:bg-slate-700 transition-all focus:outline-none focus:ring-2 focus:ring-indigo-500/50 cursor-pointer"
            aria-label={t('common.moreOptions', 'More options')}
            aria-expanded={menuOpen}
          >
            <MoreVertical className="w-3 h-3" />
          </button>
          {menuOpen && (
            <>
              <div
                className="fixed inset-0 z-10"
                onClick={(e) => {
                  e.stopPropagation();
                  setMenuOpen(false);
                }}
              />
              <div className="absolute right-0 top-full mt-2 z-20 bg-white dark:bg-slate-800 rounded-xl shadow-xl border border-slate-200 dark:border-slate-700 py-1.5 min-w-[160px] animate-in fade-in slide-in-from-top-2 duration-200">
                {/* Edit button - hidden in read-only mode */}
                {!readOnly && (
                  <button
                    onClick={(e) => {
                      e.stopPropagation();
                      onEdit();
                      setMenuOpen(false);
                    }}
                    className="w-full flex items-center gap-3 px-4 py-2.5 text-sm text-slate-700 dark:text-slate-200 hover:bg-slate-100 dark:hover:bg-slate-700 hover:text-indigo-600 dark:hover:text-indigo-400 transition-colors cursor-pointer"
                  >
                    <Pencil className="w-4 h-4" />
                    {t('common.edit', 'Edit')}
                  </button>
                )}
                {/* Clone/Duplicate button */}
                {onDuplicate && (
                  <button
                    onClick={(e) => {
                      e.stopPropagation();
                      onDuplicate();
                      setMenuOpen(false);
                    }}
                    className="w-full flex items-center gap-3 px-4 py-2.5 text-sm text-slate-700 dark:text-slate-200 hover:bg-slate-100 dark:hover:bg-slate-700 hover:text-indigo-600 dark:hover:text-indigo-400 transition-colors cursor-pointer"
                  >
                    <Copy className="w-4 h-4" />
                    {readOnly ? t('metrics.clonePanel', 'Clone Panel') : t('common.duplicate', 'Duplicate')}
                  </button>
                )}
                {/* Remove from row option - only show when panel is in a row and not read-only */}
                {!readOnly && isInRow && onRemoveFromRow && (
                  <button
                    onClick={(e) => {
                      e.stopPropagation();
                      onRemoveFromRow();
                      setMenuOpen(false);
                    }}
                    className="w-full flex items-center gap-3 px-4 py-2.5 text-sm text-slate-700 dark:text-slate-200 hover:bg-slate-100 dark:hover:bg-slate-700 hover:text-indigo-600 dark:hover:text-indigo-400 transition-colors cursor-pointer"
                  >
                    <ArrowUpFromLine className="w-4 h-4" />
                    {t('metrics.removeFromRow', 'Move out of row')}
                  </button>
                )}
                {/* Delete button - hidden in read-only mode */}
                {!readOnly && (
                  <>
                    <div className="my-1.5 mx-3 border-t border-slate-100 dark:border-slate-700" />
                    <button
                      onClick={(e) => {
                        e.stopPropagation();
                        onDelete();
                        setMenuOpen(false);
                      }}
                      className="w-full flex items-center gap-3 px-4 py-2.5 text-sm text-rose-600 dark:text-rose-400 hover:bg-rose-50 dark:hover:bg-rose-900/20 transition-colors cursor-pointer"
                    >
                      <Trash2 className="w-4 h-4" />
                      {t('common.delete', 'Delete')}
                    </button>
                  </>
                )}
              </div>
            </>
          )}
        </div>
      </div>

      {/* Panel content - flex-1 to fill remaining space */}
      <div
        className="flex-1 flex flex-col min-h-0 overflow-hidden"
        onDragStart={(e) => {
          e.preventDefault();
          e.stopPropagation();
        }}
        onDrag={(e) => {
          e.preventDefault();
          e.stopPropagation();
        }}
      >
        {renderChartContent()}
      </div>

      {/* Panel footer - subtle description */}
      {panel.description && (
        <div className="px-3 py-1.5 border-t border-slate-100 dark:border-slate-700 bg-slate-50 dark:bg-slate-800/50 flex-shrink-0">
          <p className="text-xs text-slate-500 dark:text-slate-400 line-clamp-1">
            {panel.description}
          </p>
        </div>
      )}
    </div>
  );
}
