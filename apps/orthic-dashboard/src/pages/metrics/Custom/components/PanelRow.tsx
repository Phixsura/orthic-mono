/**
 * PanelRow - Collapsible row component (Grafana Row style)
 *
 * Features:
 * - Collapsible panel group
 * - Double-click to rename
 * - Drag-drop zone for panels
 * - Remove panel from row support
 */

import { useState, useRef, useCallback } from 'react';
import { useTranslation } from 'react-i18next';
import { ChevronDown, ChevronRight, MoreVertical, Pencil, Trash2 } from 'lucide-react';
import { cn } from '@/lib/utils';
import type { RowElement } from '@/types/dashboard';
import type { Panel } from '@/types/dashboard';
import type { TimeRangeValue } from '@/components/TimeRangePicker';
import type { DashboardPanelData } from '@/hooks/useDashboardPanelsData';
import { PanelCard } from '@/components/dashboard';

interface PanelRowProps {
  row: RowElement;
  panels: Panel[];
  onToggle: () => void;
  onDelete: () => void;
  onRename: (newTitle: string) => void;
  onEditPanel: (panelId: string) => void;
  onDeletePanel: (panelId: string) => void;
  onRenamePanel?: (panelId: string, newTitle: string) => void;
  onResizePanel?: (panelId: string, width: number) => void;
  onDropPanel?: (panelId: string) => void;
  onRemovePanel?: (panelId: string) => void;
  onSwapPanel?: (targetPanelId: string, draggedPanelId: string) => void;
  onDropRow?: (draggedRowId: string) => void;
  onZoom?: (start: number, end: number) => void;
  panelsData?: Map<string, DashboardPanelData>;
  timeRangeValue: TimeRangeValue;
  getMetricDisplayName?: (metricName: string) => string | undefined;
}

export function PanelRow({
  row,
  panels,
  onToggle,
  onDelete,
  onRename,
  onEditPanel,
  onDeletePanel,
  onRenamePanel,
  onResizePanel: _onResizePanel,
  onDropPanel,
  onRemovePanel,
  onSwapPanel: _onSwapPanel,
  onDropRow,
  onZoom,
  panelsData,
  timeRangeValue,
  getMetricDisplayName,
}: PanelRowProps) {
  const { t } = useTranslation();
  const [menuOpen, setMenuOpen] = useState(false);
  const [editingTitle, setEditingTitle] = useState(false);
  const [title, setTitle] = useState(row.title);
  const [isDragOver, setIsDragOver] = useState(false);
  const [isDragOverRow, setIsDragOverRow] = useState(false);
  const clickTimeoutRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const clickCountRef = useRef(0);

  const handleTitleSave = () => {
    if (title.trim() && title !== row.title) {
      onRename(title.trim());
    } else {
      setTitle(row.title);
    }
    setEditingTitle(false);
  };

  // Handle double-click to rename
  const handleTitleClick = useCallback((e: React.MouseEvent) => {
    e.stopPropagation();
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
  }, []);

  // Drag-drop handlers for rows
  const handleRowDragStart = useCallback((e: React.DragEvent) => {
    e.dataTransfer.effectAllowed = 'move';
    e.dataTransfer.setData('application/row-id', row.id);
  }, [row.id]);

  // Drag-drop handlers for receiving panels and rows
  const handleDragOver = useCallback((e: React.DragEvent) => {
    e.preventDefault();
    e.stopPropagation();
    const hasPanelId = e.dataTransfer.types.includes('application/panel-id');
    const hasRowId = e.dataTransfer.types.includes('application/row-id');

    if (hasPanelId) {
      setIsDragOver(true);
      setIsDragOverRow(false);
      e.dataTransfer.dropEffect = 'move';
    } else if (hasRowId) {
      setIsDragOverRow(true);
      setIsDragOver(false);
      e.dataTransfer.dropEffect = 'move';
    }
  }, []);

  const handleDragLeave = useCallback((e: React.DragEvent) => {
    e.preventDefault();
    e.stopPropagation();
    setIsDragOver(false);
    setIsDragOverRow(false);
  }, []);

  const handleDrop = useCallback(
    (e: React.DragEvent) => {
      console.log('[PanelRow.handleDrop] Drop event received on row', {
        rowId: row.id,
        rowTitle: row.title,
      });

      // Check if the drop is on a panel inside the row
      const target = e.target as HTMLElement;
      const isPanelCard = target.closest('[data-panel-card]');

      // If dropping on a panel, let the panel handle it
      if (isPanelCard) {
        console.log('[PanelRow.handleDrop] Dropping on panel inside row, letting panel handle');
        return;
      }

      e.preventDefault();
      e.stopPropagation();
      setIsDragOver(false);
      setIsDragOverRow(false);

      const panelId = e.dataTransfer.getData('application/panel-id');
      const rowId = e.dataTransfer.getData('application/row-id');

      console.log('[PanelRow.handleDrop] Processing drop', {
        panelId,
        rowId,
        hasOnDropPanel: !!onDropPanel,
        hasOnDropRow: !!onDropRow,
      });

      // Handle drops on the row header
      if (panelId && onDropPanel) {
        console.log('[PanelRow] Calling onDropPanel with panelId:', panelId);
        onDropPanel(panelId);
      } else if (rowId && onDropRow) {
        console.log('[PanelRow] Calling onDropRow with rowId:', rowId);
        onDropRow(rowId);
      } else {
        console.log('[PanelRow] No handler called - panelId:', panelId, 'rowId:', rowId);
      }
    },
    [onDropPanel, onDropRow, row.id, row.title]
  );

  return (
    <div className="space-y-2">
      {/* Row header */}
      <div
        draggable={true}
        onDragStart={handleRowDragStart}
        className={cn(
          'flex items-center gap-2 px-4 py-2 bg-gray-100 dark:bg-gray-800 rounded-lg cursor-move',
          'hover:bg-gray-200 dark:hover:bg-gray-700 transition-colors group',
          isDragOver && 'ring-2 ring-primary-500 bg-primary-50 dark:bg-primary-900/20',
          isDragOverRow && 'ring-2 ring-blue-500 border-t-4 border-blue-500'
        )}
        onClick={onToggle}
        onDragOver={handleDragOver}
        onDragLeave={handleDragLeave}
        onDrop={handleDrop}
      >
        {/* Collapse icon */}
        <button className="p-0.5 text-gray-500 dark:text-gray-400">
          {row.collapsed ? (
            <ChevronRight className="w-4 h-4" />
          ) : (
            <ChevronDown className="w-4 h-4" />
          )}
        </button>

        {/* Title - double-click to edit */}
        {editingTitle ? (
          <input
            type="text"
            value={title}
            onChange={(e) => setTitle(e.target.value)}
            onBlur={handleTitleSave}
            onKeyDown={(e) => {
              if (e.key === 'Enter') handleTitleSave();
              if (e.key === 'Escape') {
                setTitle(row.title);
                setEditingTitle(false);
              }
            }}
            onClick={(e) => e.stopPropagation()}
            className="flex-1 px-2 py-0.5 text-sm font-medium bg-white dark:bg-gray-900 border border-gray-300 dark:border-gray-600 rounded focus:outline-none focus:ring-1 focus:ring-primary-500"
            autoFocus
          />
        ) : (
          <span
            className="flex-1 text-sm font-medium text-gray-700 dark:text-gray-300 cursor-text select-none"
            onClick={handleTitleClick}
            title={t('metrics.doubleClickToRename', 'Double-click to rename')}
          >
            {row.title}
          </span>
        )}

        {/* Panel count */}
        <span className="text-xs text-gray-500 dark:text-gray-400">
          {panels.length} {panels.length === 1 ? 'panel' : 'panels'}
        </span>

        {/* Menu */}
        <div className="relative opacity-0 group-hover:opacity-100 transition-opacity">
          <button
            onClick={(e) => {
              e.stopPropagation();
              setMenuOpen(!menuOpen);
            }}
            className="p-1 text-gray-400 hover:text-gray-600 dark:hover:text-gray-300 rounded"
          >
            <MoreVertical className="w-4 h-4" />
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
              <div className="absolute right-0 top-full mt-1 z-20 bg-white dark:bg-gray-800 rounded-lg shadow-lg border border-gray-200 dark:border-gray-700 py-1 min-w-[120px]">
                <button
                  onClick={(e) => {
                    e.stopPropagation();
                    setEditingTitle(true);
                    setMenuOpen(false);
                  }}
                  className="w-full flex items-center gap-2 px-3 py-2 text-sm text-gray-700 dark:text-gray-300 hover:bg-gray-100 dark:hover:bg-gray-700"
                >
                  <Pencil className="w-4 h-4" />
                  {t('metrics.renameRow', 'Rename')}
                </button>
                <hr className="my-1 border-gray-200 dark:border-gray-700" />
                <button
                  onClick={(e) => {
                    e.stopPropagation();
                    onDelete();
                    setMenuOpen(false);
                  }}
                  className="w-full flex items-center gap-2 px-3 py-2 text-sm text-red-600 dark:text-red-400 hover:bg-red-50 dark:hover:bg-red-900/20"
                >
                  <Trash2 className="w-4 h-4" />
                  {t('metrics.deleteRow', 'Delete Row')}
                </button>
              </div>
            </>
          )}
        </div>
      </div>

      {/* Row content - panels */}
      {!row.collapsed && panels.length > 0 && (
        <div className="grid grid-cols-12 gap-4 pl-6">
          {/* Render panels in order */}
          {panels.map((panel) => {
            const panelData = panelsData?.get(panel.id);
            return (
              <div
                key={panel.id}
                style={{
                  gridColumn: `span ${Math.min(panel.gridPos.w, 12)}`,
                }}
              >
                <PanelCard
                  panel={panel}
                  onEdit={() => onEditPanel(panel.id)}
                  onDelete={() => onDeletePanel(panel.id)}
                  onRename={onRenamePanel ? (newTitle) => onRenamePanel(panel.id, newTitle) : undefined}
                  onRemoveFromRow={onRemovePanel ? () => onRemovePanel(panel.id) : undefined}
                  isInRow={true}
                  queries={panelData?.queries}
                  batchResults={panelData?.batchResults}
                  config={panelData?.config}
                  timeRangeValue={timeRangeValue}
                  isLoading={panelData?.isLoading}
                  getMetricDisplayName={getMetricDisplayName}
                  onZoom={onZoom}
                />
              </div>
            );
          })}
        </div>
      )}
    </div>
  );
}
