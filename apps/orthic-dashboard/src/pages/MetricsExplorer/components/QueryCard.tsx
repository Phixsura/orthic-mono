/**
 * Query Card Component
 *
 * Grafana-style query editor card supporting both Builder and Code modes.
 */

import { useState, useRef, useEffect } from 'react';
import { useTranslation } from 'react-i18next';
import {
  ChevronDown,
  ChevronRight,
  Plus,
  Eye,
  EyeOff,
  Copy,
  Trash2,
  GripVertical,
  Code,
  Layers,
  Tag,
} from 'lucide-react';
import type { Query, Operation, AppliedOperation, MinInterval, QueryType } from '@/types/metricsExplorer';
import { MIN_INTERVAL_OPTIONS } from '@/types/metricsExplorer';
import { groupMetricsByCategory, CATEGORY_ORDER } from '@/hooks/useMetricsRegistry';
import { REF_ID_COLORS } from '../constants';
import { OperationsMenu } from './OperationsMenu';
import { AppliedOperationCard } from './AppliedOperationCard';
import { LabelFilterRow } from './LabelFilterRow';

interface QueryCardProps {
  query: Query;
  metricsByCategory: ReturnType<typeof groupMetricsByCategory> | null;
  registryData: { categories: { id: string; name: string }[] } | undefined;
  availableLabels: string[];
  dateRange: { start: string; end: string };
  onUpdate: (updates: Partial<Query>) => void;
  onRemove: () => void;
  onDuplicate: () => void;
  onToggleVisibility: () => void;
  onToggleCollapse: () => void;
  canRemove: boolean;
}

export function QueryCard({
  query,
  metricsByCategory,
  registryData,
  availableLabels,
  dateRange,
  onUpdate,
  onRemove,
  onDuplicate,
  onToggleVisibility,
  onToggleCollapse,
  canRemove,
}: QueryCardProps) {
  const { t } = useTranslation();
  const [showOperationsMenu, setShowOperationsMenu] = useState(false);
  const operationsButtonRef = useRef<HTMLButtonElement>(null);

  // Close menu when clicking outside
  useEffect(() => {
    function handleClickOutside(event: MouseEvent) {
      if (operationsButtonRef.current && !operationsButtonRef.current.contains(event.target as Node)) {
        const menu = document.querySelector(`[data-operations-menu="${query.id}"]`);
        if (menu && !menu.contains(event.target as Node)) {
          setShowOperationsMenu(false);
        }
      }
    }
    document.addEventListener('mousedown', handleClickOutside);
    return () => document.removeEventListener('mousedown', handleClickOutside);
  }, [query.id]);

  const addFilter = () => {
    onUpdate({
      filters: [...query.filters, { id: `filter-${Date.now()}`, label: '', operator: '=', value: '' }],
    });
  };

  const updateFilter = (id: string, updated: typeof query.filters[0]) => {
    onUpdate({
      filters: query.filters.map((f) => (f.id === id ? updated : f)),
    });
  };

  const removeFilter = (id: string) => {
    onUpdate({
      filters: query.filters.filter((f) => f.id !== id),
    });
  };

  const addOperation = (operation: Operation) => {
    const defaultParams: Record<string, string | number | string[]> = {};
    operation.params?.forEach((param) => {
      if (param.type === 'label') {
        defaultParams[param.name] = [];
      } else if (param.default !== undefined) {
        defaultParams[param.name] = param.default;
      }
    });

    const applied: AppliedOperation = {
      id: `op-${Date.now()}`,
      operation,
      params: defaultParams,
    };

    onUpdate({ operations: [...query.operations, applied] });
    setShowOperationsMenu(false);
  };

  const updateOperationParams = (opId: string, params: Record<string, string | number | string[]>) => {
    onUpdate({
      operations: query.operations.map((op) => (op.id === opId ? { ...op, params } : op)),
    });
  };

  const removeOperation = (opId: string) => {
    onUpdate({
      operations: query.operations.filter((op) => op.id !== opId),
    });
  };

  const queryColor = REF_ID_COLORS[query.refId] || '#6366F1';

  return (
    <div
      className={`bg-white rounded-lg border shadow-sm ${query.visible ? 'border-slate-200' : 'border-slate-300 opacity-60'}`}
    >
      {/* Query Header */}
      <div className="flex items-center gap-2 px-3 py-2 border-b border-slate-200 bg-slate-50/50">
        {/* Drag handle */}
        <div className="text-slate-400 cursor-grab hover:text-slate-600">
          <GripVertical className="w-4 h-4" />
        </div>

        {/* RefId badge */}
        <button onClick={onToggleCollapse} className="flex items-center gap-2">
          <span
            className="w-6 h-6 flex items-center justify-center text-xs font-bold rounded"
            style={{ backgroundColor: queryColor, color: '#171717' }}
          >
            {query.refId}
          </span>
          <ChevronRight
            className={`w-4 h-4 text-slate-400 transition-transform ${!query.collapsed ? 'rotate-90' : ''}`}
          />
        </button>

        {/* Query preview when collapsed */}
        {query.collapsed && (
          <span className="text-sm text-slate-500 truncate flex-1 font-mono">
            {query.mode === 'code'
              ? query.promql.slice(0, 50) + (query.promql.length > 50 ? '...' : '') || 'Empty query'
              : query.metric.replace('orthic_gateway_', '')}
          </span>
        )}

        {/* Spacer */}
        <div className="flex-1" />

        {/* Action buttons */}
        <div className="flex items-center gap-1">
          {/* Toggle visibility */}
          <button
            onClick={onToggleVisibility}
            className={`p-1.5 rounded transition-colors ${query.visible ? 'text-slate-600 hover:bg-slate-100' : 'text-slate-400 hover:bg-slate-100'}`}
            title={query.visible ? t('metrics.hideQuery', 'Hide in chart') : t('metrics.showQuery', 'Show in chart')}
          >
            {query.visible ? <Eye className="w-4 h-4" /> : <EyeOff className="w-4 h-4" />}
          </button>

          {/* Duplicate */}
          <button
            onClick={onDuplicate}
            className="p-1.5 text-slate-400 hover:text-slate-600 hover:bg-slate-100 rounded transition-colors"
            title={t('metrics.duplicateQuery', 'Duplicate query')}
          >
            <Copy className="w-4 h-4" />
          </button>

          {/* Remove */}
          {canRemove && (
            <button
              onClick={onRemove}
              className="p-1.5 text-slate-400 hover:text-error-500 hover:bg-slate-100 rounded transition-colors"
              title={t('metrics.removeQuery', 'Remove query')}
            >
              <Trash2 className="w-4 h-4" />
            </button>
          )}
        </div>
      </div>

      {/* Query Body - collapsible */}
      {!query.collapsed && (
        <div className="p-3 space-y-3">
          {/* Mode Toggle - Builder vs Code */}
          <div className="flex items-center gap-2 pb-2 border-b border-slate-200">
            <button
              onClick={() => onUpdate({ mode: 'builder' })}
              className={`flex items-center gap-1.5 px-2.5 py-1 text-xs rounded transition-colors ${
                query.mode === 'builder'
                  ? 'bg-primary-500 text-white'
                  : 'bg-slate-100 text-slate-500 hover:text-slate-700 hover:bg-slate-200'
              }`}
            >
              <Layers className="w-3.5 h-3.5" />
              {t('metrics.builder', 'Builder')}
            </button>
            <button
              onClick={() => onUpdate({ mode: 'code' })}
              className={`flex items-center gap-1.5 px-2.5 py-1 text-xs rounded transition-colors ${
                query.mode === 'code'
                  ? 'bg-primary-500 text-white'
                  : 'bg-slate-100 text-slate-500 hover:text-slate-700 hover:bg-slate-200'
              }`}
            >
              <Code className="w-3.5 h-3.5" />
              {t('metrics.code', 'Code')}
            </button>
          </div>

          {query.mode === 'builder' ? (
            <>
              {/* Metric Row */}
              <div className="flex items-center gap-3">
                <span className="text-xs text-slate-500 w-16 flex-shrink-0">{t('metrics.metric', 'Metric')}</span>
                <div className="relative flex-1">
                  <select
                    className="w-full appearance-none bg-white border border-slate-300 text-slate-700 text-sm rounded px-3 py-1.5 pr-8 outline-none focus:border-primary-500 focus:ring-1 focus:ring-primary-500"
                    value={query.metric}
                    onChange={(e) => onUpdate({ metric: e.target.value })}
                  >
                    {metricsByCategory ? (
                      CATEGORY_ORDER.map((category) => {
                        const categoryMetrics = metricsByCategory[category];
                        if (!categoryMetrics || categoryMetrics.length === 0) return null;
                        return (
                          <optgroup
                            key={category}
                            label={registryData?.categories.find((c) => c.id === category)?.name || category}
                          >
                            {categoryMetrics.map((m) => (
                              <option key={m.name} value={m.name}>
                                {m.display_name}
                              </option>
                            ))}
                          </optgroup>
                        );
                      })
                    ) : (
                      <option value="orthic_gateway_requests_total">{t('metrics.requests')}</option>
                    )}
                  </select>
                  <ChevronDown className="absolute right-2.5 top-1/2 -translate-y-1/2 w-4 h-4 text-slate-400 pointer-events-none" />
                </div>
              </div>

              {/* Label Filters */}
              <div className="flex items-start gap-3">
                <span className="text-xs text-slate-500 w-16 flex-shrink-0 pt-1.5">
                  {t('metrics.labelFilters', 'Filters')}
                </span>
                <div className="flex-1 space-y-2">
                  {query.filters.length === 0 ? (
                    <span className="text-xs text-slate-400">{t('metrics.noFilters', 'No filters')}</span>
                  ) : (
                    query.filters.map((filter) => (
                      <LabelFilterRow
                        key={filter.id}
                        filter={filter}
                        availableLabels={availableLabels}
                        onUpdate={(updated) => updateFilter(filter.id, updated)}
                        onRemove={() => removeFilter(filter.id)}
                        dateRange={dateRange}
                      />
                    ))
                  )}
                  <button onClick={addFilter} className="flex items-center gap-1 text-xs text-primary-500 hover:text-primary-600">
                    <Plus className="w-3 h-3" />
                    {t('metrics.addFilter', 'Add filter')}
                  </button>
                </div>
              </div>

              {/* Operations */}
              <div className="flex items-start gap-3">
                <span className="text-xs text-slate-500 w-16 flex-shrink-0 pt-1.5">
                  {t('metrics.operations', 'Operations')}
                </span>
                <div className="flex-1 space-y-2">
                  {query.operations.map((applied) => (
                    <AppliedOperationCard
                      key={applied.id}
                      applied={applied}
                      availableLabels={availableLabels}
                      onUpdateParams={(params) => updateOperationParams(applied.id, params)}
                      onRemove={() => removeOperation(applied.id)}
                    />
                  ))}

                  {/* + Operations button */}
                  <div className="relative">
                    <button
                      ref={operationsButtonRef}
                      onClick={() => setShowOperationsMenu(!showOperationsMenu)}
                      className="flex items-center gap-1 text-xs text-primary-500 hover:text-primary-600"
                    >
                      <Plus className="w-3 h-3" />
                      {t('metrics.addOperation', 'Add operation')}
                    </button>

                    {showOperationsMenu && (
                      <div data-operations-menu={query.id}>
                        <OperationsMenu onSelectOperation={addOperation} triggerRef={operationsButtonRef} />
                      </div>
                    )}
                  </div>
                </div>
              </div>
            </>
          ) : (
            /* Code Mode - PromQL Input */
            <div className="space-y-2">
              <div className="flex items-center gap-2 text-xs text-slate-500">
                <Code className="w-3.5 h-3.5" />
                <span>PromQL</span>
              </div>
              <textarea
                value={query.promql}
                onChange={(e) => onUpdate({ promql: e.target.value })}
                placeholder={t(
                  'metrics.promqlPlaceholder',
                  'Enter PromQL expression...\nExample: sum(rate(orthic_gateway_requests_total[5m])) by (provider)'
                )}
                className="w-full h-24 px-3 py-2 bg-slate-50 border border-slate-300 rounded text-sm text-slate-700 font-mono placeholder-slate-400 outline-none focus:border-primary-500 focus:ring-1 focus:ring-primary-500 resize-none"
                spellCheck={false}
              />
              <div className="text-xs text-slate-400">
                {t('metrics.promqlHelp', 'Use standard PromQL syntax. Variables: $__rate_interval, $__range')}
              </div>
            </div>
          )}

          {/* Legend Format - Common to both modes */}
          <div className="flex items-center gap-3 pt-2 border-t border-slate-200">
            <span className="text-xs text-slate-500 w-16 flex-shrink-0 flex items-center gap-1">
              <Tag className="w-3 h-3" />
              {t('metrics.legend', 'Legend')}
            </span>
            <input
              type="text"
              value={query.legendFormat}
              onChange={(e) => onUpdate({ legendFormat: e.target.value })}
              placeholder={t('metrics.legendFormatPlaceholder', 'Auto (use $tag_xxx for labels)')}
              className="flex-1 px-2.5 py-1 bg-white border border-slate-300 rounded text-xs text-slate-700 placeholder-slate-400 outline-none focus:border-primary-500 focus:ring-1 focus:ring-primary-500"
            />
          </div>

          {/* Query Options - Grafana style */}
          <div className="flex flex-wrap items-center gap-4 pt-2 border-t border-slate-200">
            {/* Min interval */}
            <div className="flex items-center gap-2">
              <span className="text-xs text-slate-500">{t('metrics.minInterval', 'Min interval')}</span>
              <select
                value={query.minInterval}
                onChange={(e) => onUpdate({ minInterval: e.target.value as MinInterval })}
                className="px-2 py-1 bg-white border border-slate-300 rounded text-xs text-slate-700 outline-none focus:border-primary-500 focus:ring-1 focus:ring-primary-500"
              >
                {MIN_INTERVAL_OPTIONS.map((opt) => (
                  <option key={opt} value={opt}>
                    {opt === 'auto' ? t('metrics.auto', 'Auto') : opt}
                  </option>
                ))}
              </select>
            </div>

            {/* Type */}
            <div className="flex items-center gap-2">
              <span className="text-xs text-slate-500">{t('metrics.queryType', 'Type')}</span>
              <select
                value={query.queryType}
                onChange={(e) => onUpdate({ queryType: e.target.value as QueryType })}
                className="px-2 py-1 bg-white border border-slate-300 rounded text-xs text-slate-700 outline-none focus:border-primary-500 focus:ring-1 focus:ring-primary-500"
              >
                <option value="range">{t('metrics.range', 'Range')}</option>
                <option value="instant">{t('metrics.instant', 'Instant')}</option>
              </select>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
