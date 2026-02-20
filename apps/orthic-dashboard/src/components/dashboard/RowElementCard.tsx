/**
 * RowElementCard - Row header component (Grafana-style)
 *
 * Features:
 * - Draggable ONLY when collapsed (Grafana behavior)
 * - Collapsible
 * - Double-click to rename
 * - Delete action
 * - Uses react-grid-layout's grid-drag-handle class
 */

import { useState, useCallback, useRef, useEffect } from 'react';
import { useTranslation } from 'react-i18next';
import { ChevronRight, Trash2, GripVertical } from 'lucide-react';
import { cn } from '@/lib/utils';
import type { RowElement } from '@/types/dashboard';

interface RowElementCardProps {
  row: RowElement;
  onToggle: () => void;
  onRename: (newTitle: string) => void;
  onDelete: () => void;
}

export function RowElementCard({ row, onToggle, onRename, onDelete }: RowElementCardProps) {
  const { t } = useTranslation();
  const [editingTitle, setEditingTitle] = useState(false);
  const [title, setTitle] = useState(row.title);
  const clickTimeoutRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const clickCountRef = useRef(0);

  // Sync title state when prop changes (fix bug #2)
  useEffect(() => {
    if (!editingTitle) {
      setTitle(row.title);
    }
  }, [row.title, editingTitle]);

  // Cleanup timeout on unmount (fix bug #3)
  useEffect(() => {
    return () => {
      if (clickTimeoutRef.current) {
        clearTimeout(clickTimeoutRef.current);
      }
    };
  }, []);

  // Grafana-style: Row only draggable when collapsed
  const isDraggable = row.collapsed && !editingTitle;

  const handleTitleSave = useCallback(() => {
    if (title.trim() && title !== row.title) {
      onRename(title.trim());
    } else {
      setTitle(row.title);
    }
    setEditingTitle(false);
  }, [title, row.title, onRename]);

  // Handle double-click to rename
  const handleTitleClick = useCallback(
    (e: React.MouseEvent) => {
      e.stopPropagation();
      clickCountRef.current += 1;

      if (clickTimeoutRef.current) {
        clearTimeout(clickTimeoutRef.current);
      }

      if (clickCountRef.current === 2) {
        clickCountRef.current = 0;
        setEditingTitle(true);
      } else {
        clickTimeoutRef.current = setTimeout(() => {
          clickCountRef.current = 0;
        }, 300);
      }
    },
    []
  );

  return (
    <div
      className={cn(
        // Base styles
        'flex items-center gap-2 px-3 py-1 rounded-lg transition-colors group',
        'bg-slate-50 dark:bg-slate-800 border border-slate-200 dark:border-slate-700',
        'hover:bg-white dark:hover:bg-slate-700 hover:border-slate-300 dark:hover:border-slate-600 hover:shadow-sm',
        // Grafana-style: add grid-drag-handle class only when collapsed
        isDraggable && 'grid-drag-handle cursor-grab active:cursor-grabbing'
      )}
    >
      {/* Drag handle - only visible when collapsed (draggable) */}
      {isDraggable && (
        <div className="text-slate-400 dark:text-slate-500 group-hover:text-slate-500 dark:group-hover:text-slate-400 transition-colors" aria-hidden="true">
          <GripVertical className="w-3 h-3" />
        </div>
      )}

      {/* Collapse toggle */}
      <button
        onClick={onToggle}
        aria-expanded={!row.collapsed}
        aria-label={row.collapsed ? t('metrics.expandRow', 'Expand row') : t('metrics.collapseRow', 'Collapse row')}
        className={cn(
          "p-0.5 text-slate-400 dark:text-slate-500 hover:text-indigo-600 dark:hover:text-indigo-400 rounded transition-colors cursor-pointer",
          "focus:outline-none focus-visible:ring-2 focus-visible:ring-indigo-500/50",
          !row.collapsed && "text-indigo-600 dark:text-indigo-400"
        )}
      >
        <ChevronRight className={cn(
          "w-4 h-4 transition-transform",
          !row.collapsed && "rotate-90"
        )} />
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
          className="flex-1 px-2 py-0.5 text-xs font-medium bg-white dark:bg-slate-900 text-slate-700 dark:text-slate-200 border border-indigo-300 dark:border-indigo-600 rounded focus:outline-none focus:ring-2 focus:ring-indigo-500/50 grid-drag-cancel"
          autoFocus
        />
      ) : (
        <span
          className="flex-1 text-xs font-medium text-slate-600 dark:text-slate-300 cursor-text select-none hover:text-indigo-600 dark:hover:text-indigo-400 transition-colors"
          onClick={handleTitleClick}
          title={t('metrics.doubleClickToRename', 'Double-click to rename')}
        >
          {row.title}
        </span>
      )}

      {/* Collapsed indicator badge */}
      {row.collapsed && (
        <span className="px-1.5 py-0.5 text-[10px] font-medium text-slate-500 dark:text-slate-400 bg-slate-200 dark:bg-slate-700 rounded">
          {t('metrics.collapsed', 'Collapsed')}
        </span>
      )}

      {/* Delete button - always visible for accessibility */}
      <button
        onClick={(e) => {
          e.stopPropagation();
          onDelete();
        }}
        aria-label={t('metrics.deleteRow', 'Delete row')}
        className="p-0.5 text-slate-400 dark:text-slate-500 hover:text-rose-500 dark:hover:text-rose-400 rounded transition-colors cursor-pointer focus:outline-none focus-visible:ring-2 focus-visible:ring-rose-500/50 grid-drag-cancel"
      >
        <Trash2 className="w-3.5 h-3.5" />
      </button>
    </div>
  );
}
