/**
 * Operations Menu Component
 *
 * Grafana-style dropdown menu for selecting PromQL operations.
 */

import { useState, useMemo, useRef, useEffect } from 'react';
import { useTranslation } from 'react-i18next';
import { ChevronDown, ChevronRight } from 'lucide-react';
import type { Operation, OperationCategory } from '@/types/metricsExplorer';
import { OPERATIONS, OPERATION_CATEGORIES } from '../constants';

interface OperationsMenuProps {
  onSelectOperation: (operation: Operation) => void;
  triggerRef: React.RefObject<HTMLButtonElement>;
}

export function OperationsMenu({ onSelectOperation, triggerRef }: OperationsMenuProps) {
  const { t } = useTranslation();
  const [searchQuery, setSearchQuery] = useState('');
  const [expandedCategory, setExpandedCategory] = useState<OperationCategory | null>(null);
  const [openUpward, setOpenUpward] = useState(false);
  const menuRef = useRef<HTMLDivElement>(null);

  // Determine if menu should open upward based on available space
  useEffect(() => {
    if (triggerRef.current) {
      const buttonRect = triggerRef.current.getBoundingClientRect();
      const spaceBelow = window.innerHeight - buttonRect.bottom;
      const menuHeight = 340; // approximate max height (max-h-80 = 320px + search input)
      setOpenUpward(spaceBelow < menuHeight);
    }
  }, [triggerRef]);

  // Filter operations by search query
  const filteredOperations = useMemo(() => {
    if (!searchQuery) return OPERATIONS;
    const query = searchQuery.toLowerCase();
    return OPERATIONS.filter(
      (op) => op.name.toLowerCase().includes(query) || op.description?.toLowerCase().includes(query)
    );
  }, [searchQuery]);

  // Group operations by category
  const operationsByCategory = useMemo(() => {
    const grouped: Record<OperationCategory, Operation[]> = {
      aggregations: [],
      range_functions: [],
      functions: [],
      binary_operations: [],
      trigonometric: [],
      time_functions: [],
    };
    filteredOperations.forEach((op) => {
      grouped[op.category].push(op);
    });
    return grouped;
  }, [filteredOperations]);

  return (
    <div
      ref={menuRef}
      className={`absolute left-0 w-64 bg-white border border-slate-200 rounded-lg shadow-lg z-50 overflow-hidden ${
        openUpward ? 'bottom-full mb-1' : 'top-full mt-1'
      }`}
    >
      {/* Search input */}
      <div className="p-2 border-b border-slate-200">
        <div className="relative">
          <input
            type="text"
            value={searchQuery}
            onChange={(e) => setSearchQuery(e.target.value)}
            placeholder={t('metrics.searchOperations', 'Search')}
            className="w-full px-3 py-1.5 text-sm bg-slate-50 border border-slate-300 rounded text-slate-700 placeholder-slate-400 outline-none focus:border-primary-500 focus:ring-1 focus:ring-primary-500"
            autoFocus
          />
          <ChevronDown className="absolute right-2.5 top-1/2 -translate-y-1/2 w-4 h-4 text-slate-400" />
        </div>
      </div>

      {/* Category list */}
      <div className="max-h-80 overflow-y-auto">
        {OPERATION_CATEGORIES.map((category) => {
          const categoryOps = operationsByCategory[category.id];
          if (categoryOps.length === 0) return null;

          const isExpanded = expandedCategory === category.id || !!searchQuery;

          return (
            <div key={category.id}>
              <button
                onClick={() => setExpandedCategory(isExpanded && !searchQuery ? null : category.id)}
                className="w-full flex items-center justify-between px-3 py-2 text-sm text-slate-700 hover:bg-slate-50"
              >
                <span className="flex items-center gap-2">
                  <span className="w-5 text-center text-slate-400 font-mono">{category.icon}</span>
                  {t(`metrics.operations.${category.id}`, category.name)}
                </span>
                <ChevronRight
                  className={`w-4 h-4 text-slate-400 transition-transform ${isExpanded ? 'rotate-90' : ''}`}
                />
              </button>

              {isExpanded && (
                <div className="bg-slate-50/50">
                  {categoryOps.map((op) => (
                    <button
                      key={op.id}
                      onClick={() => onSelectOperation(op)}
                      className="w-full px-3 py-1.5 pl-10 text-left text-sm text-slate-600 hover:bg-slate-100 hover:text-slate-900 flex items-center justify-between group"
                    >
                      <span>{op.name}</span>
                      {op.description && (
                        <span className="text-xs text-slate-400 group-hover:text-slate-500 truncate max-w-[120px]">
                          {op.description}
                        </span>
                      )}
                    </button>
                  ))}
                </div>
              )}
            </div>
          );
        })}
      </div>
    </div>
  );
}
