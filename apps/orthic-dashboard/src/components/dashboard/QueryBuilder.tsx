/**
 * QueryBuilder - Configure metrics queries for panels
 *
 * Features:
 * - Aggregation selection based on metric type
 * - Filter builder with label/value selection
 * - Group by selector
 * - PromQL preview
 */

import { useState, useMemo } from 'react';
import { useTranslation } from 'react-i18next';
import { Plus, X, ChevronDown, Code2 } from 'lucide-react';
import { useQuery } from '@tanstack/react-query';
import { useMetricInfo, useAggregations } from '@/hooks/useMetricsRegistry';
import { metricsApi, Aggregation } from '@/api/metrics';
import type { PanelQuery } from '@/types/dashboard';

interface QueryBuilderProps {
  query: PanelQuery;
  onChange: (query: PanelQuery) => void;
  onDelete?: () => void;
  showDelete?: boolean;
}

export function QueryBuilder({ query, onChange, onDelete, showDelete = true }: QueryBuilderProps) {
  const { t } = useTranslation();
  const { metric: metricInfo } = useMetricInfo(query.metric);
  const { aggregations } = useAggregations(metricInfo?.metric_type || 'gauge');
  const [showPromQL, setShowPromQL] = useState(false);

  // Generate PromQL preview
  const promql = useMemo(() => {
    if (!query.metric) return '';

    let q = query.metric;

    // Add filters
    const filters = query.filters || {};
    const filterParts = Object.entries(filters).map(([key, value]) => {
      if (Array.isArray(value)) {
        return `${key}=~"${value.join('|')}"`;
      }
      return `${key}="${value}"`;
    });

    if (filterParts.length > 0) {
      q = `${q}{${filterParts.join(',')}}`;
    }

    // Add aggregation
    const agg = query.aggregation || 'rate';
    const groupBy = query.groupBy || [];

    switch (agg) {
      case 'rate':
        q = `rate(${q}[5m])`;
        break;
      case 'increase':
        q = `increase(${q}[5m])`;
        break;
      case 'p50':
      case 'p90':
      case 'p95':
      case 'p99':
        const quantile = agg === 'p50' ? 0.5 : agg === 'p90' ? 0.9 : agg === 'p95' ? 0.95 : 0.99;
        q = `histogram_quantile(${quantile}, sum by (le${groupBy.length > 0 ? ',' + groupBy.join(',') : ''}) (rate(${query.metric}_bucket{${filterParts.join(',')}}[5m])))`;
        return q;
      default:
        // For gauge aggregations
        break;
    }

    // Add group by
    if (groupBy.length > 0) {
      q = `${agg} by (${groupBy.join(',')}) (${q})`;
    } else {
      q = `${agg}(${q})`;
    }

    return q;
  }, [query]);

  const handleAggregationChange = (agg: Aggregation) => {
    onChange({ ...query, aggregation: agg });
  };

  const handleGroupByChange = (labels: string[]) => {
    onChange({ ...query, groupBy: labels });
  };

  const handleFilterAdd = (label: string, value: string) => {
    const newFilters = { ...query.filters, [label]: value };
    onChange({ ...query, filters: newFilters });
  };

  const handleFilterRemove = (label: string) => {
    const newFilters = { ...query.filters };
    delete newFilters[label];
    onChange({ ...query, filters: newFilters });
  };

  return (
    <div className="border border-gray-200 dark:border-gray-700 rounded-lg">
      {/* Query Header */}
      <div className="flex items-center justify-between px-3 py-2 bg-gray-50 dark:bg-gray-800 border-b border-gray-200 dark:border-gray-700 rounded-t-lg">
        <div className="flex items-center gap-2">
          <div
            className="w-3 h-3 rounded-full"
            style={{ backgroundColor: query.color || '#6366f1' }}
          />
          <span className="text-sm font-medium text-gray-700 dark:text-gray-300">
            {query.legend || metricInfo?.display_name || query.metric || t('dashboard.queryBuilder.query')}
          </span>
        </div>
        <div className="flex items-center gap-2">
          <button
            onClick={() => setShowPromQL(!showPromQL)}
            className={`p-1 rounded hover:bg-gray-200 dark:hover:bg-gray-700 ${
              showPromQL ? 'text-primary-600' : 'text-gray-400'
            }`}
            title={t('dashboard.queryBuilder.showPromQL')}
          >
            <Code2 className="w-4 h-4" />
          </button>
          {showDelete && onDelete && (
            <button
              onClick={onDelete}
              className="p-1 text-gray-400 hover:text-red-600 rounded hover:bg-gray-200 dark:hover:bg-gray-700"
              title={t('dashboard.queryBuilder.deleteQuery')}
            >
              <X className="w-4 h-4" />
            </button>
          )}
        </div>
      </div>

      {/* Query Config */}
      <div className="p-3 space-y-3">
        {/* Metric Display */}
        <div>
          <label className="block text-xs font-medium text-gray-500 dark:text-gray-400 mb-1">
            {t('dashboard.queryBuilder.metric')}
          </label>
          <div className="text-sm text-gray-900 dark:text-white font-mono bg-gray-100 dark:bg-gray-700 px-2 py-1 rounded">
            {query.metric || t('dashboard.queryBuilder.noMetricSelected')}
          </div>
        </div>

        {/* Aggregation */}
        <div>
          <label className="block text-xs font-medium text-gray-500 dark:text-gray-400 mb-1">
            {t('dashboard.queryBuilder.aggregation')}
          </label>
          <select
            value={query.aggregation}
            onChange={(e) => handleAggregationChange(e.target.value as Aggregation)}
            className="w-full px-2 py-1.5 text-sm border border-gray-300 rounded-lg focus:ring-2 focus:ring-primary-500 focus:border-primary-500 dark:bg-gray-700 dark:border-gray-600 dark:text-white"
          >
            {aggregations.map((agg) => (
              <option key={agg.value} value={agg.value}>
                {agg.label}
              </option>
            ))}
          </select>
        </div>

        {/* Filters */}
        <FilterBuilder
          metric={query.metric}
          filters={query.filters || {}}
          availableLabels={metricInfo?.labels || []}
          onAdd={handleFilterAdd}
          onRemove={handleFilterRemove}
        />

        {/* Group By */}
        <GroupBySelector
          labels={metricInfo?.labels || []}
          selected={query.groupBy || []}
          onChange={handleGroupByChange}
        />

        {/* Legend */}
        <div>
          <label className="block text-xs font-medium text-gray-500 dark:text-gray-400 mb-1">
            {t('dashboard.queryBuilder.legendOptional')}
          </label>
          <input
            type="text"
            value={query.legend || ''}
            onChange={(e) => onChange({ ...query, legend: e.target.value })}
            placeholder={t('dashboard.queryBuilder.customLegend')}
            className="w-full px-2 py-1.5 text-sm border border-gray-300 rounded-lg focus:ring-2 focus:ring-primary-500 focus:border-primary-500 dark:bg-gray-700 dark:border-gray-600 dark:text-white"
          />
        </div>

        {/* PromQL Preview */}
        {showPromQL && (
          <div>
            <label className="block text-xs font-medium text-gray-500 dark:text-gray-400 mb-1">
              {t('dashboard.queryBuilder.promqlPreview')}
            </label>
            <div className="text-xs font-mono bg-gray-900 text-green-400 p-2 rounded overflow-x-auto">
              {promql || '...'}
            </div>
          </div>
        )}
      </div>
    </div>
  );
}

// ==================== Filter Builder ====================

interface FilterBuilderProps {
  metric: string;
  filters: Record<string, string | string[]>;
  availableLabels: string[];
  onAdd: (label: string, value: string) => void;
  onRemove: (label: string) => void;
}

function FilterBuilder({ filters, availableLabels, onAdd, onRemove }: FilterBuilderProps) {
  const { t } = useTranslation();
  const [isAdding, setIsAdding] = useState(false);
  const [newLabel, setNewLabel] = useState('');
  const [newValue, setNewValue] = useState('');

  // Fetch label values
  const { data: labelValues } = useQuery({
    queryKey: ['metrics', 'label', newLabel, 'values'],
    queryFn: () => metricsApi.listLabelValues(newLabel),
    enabled: !!newLabel,
    staleTime: 5 * 60 * 1000,
  });

  const unusedLabels = availableLabels.filter((l) => !(l in filters));

  const handleAdd = () => {
    if (newLabel && newValue) {
      onAdd(newLabel, newValue);
      setNewLabel('');
      setNewValue('');
      setIsAdding(false);
    }
  };

  return (
    <div>
      <label className="block text-xs font-medium text-gray-500 dark:text-gray-400 mb-1">
        {t('common.filters')}
      </label>

      {/* Existing Filters */}
      <div className="space-y-1 mb-2">
        {Object.entries(filters).map(([label, value]) => (
          <div
            key={label}
            className="flex items-center gap-2 px-2 py-1 bg-gray-100 dark:bg-gray-700 rounded text-sm"
          >
            <span className="text-gray-600 dark:text-gray-400">{label}</span>
            <span className="text-gray-400">=</span>
            <span className="text-gray-900 dark:text-white font-medium">
              {Array.isArray(value) ? value.join(' | ') : value}
            </span>
            <button
              onClick={() => onRemove(label)}
              className="ml-auto p-0.5 text-gray-400 hover:text-red-600"
              title={t('dashboard.queryBuilder.removeFilter')}
            >
              <X className="w-3 h-3" />
            </button>
          </div>
        ))}
      </div>

      {/* Add Filter */}
      {isAdding ? (
        <div className="flex items-center gap-2">
          <select
            value={newLabel}
            onChange={(e) => setNewLabel(e.target.value)}
            className="flex-1 px-2 py-1 text-sm border border-gray-300 rounded focus:ring-2 focus:ring-primary-500 dark:bg-gray-700 dark:border-gray-600 dark:text-white"
          >
            <option value="">{t('dashboard.queryBuilder.selectLabel')}</option>
            {unusedLabels.map((l) => (
              <option key={l} value={l}>
                {l}
              </option>
            ))}
          </select>
          <select
            value={newValue}
            onChange={(e) => setNewValue(e.target.value)}
            disabled={!newLabel}
            className="flex-1 px-2 py-1 text-sm border border-gray-300 rounded focus:ring-2 focus:ring-primary-500 dark:bg-gray-700 dark:border-gray-600 dark:text-white disabled:opacity-50"
          >
            <option value="">{t('dashboard.queryBuilder.selectValue')}</option>
            {labelValues?.map((v) => (
              <option key={v} value={v}>
                {v}
              </option>
            ))}
          </select>
          <button
            onClick={handleAdd}
            disabled={!newLabel || !newValue}
            className="p-1 text-primary-600 hover:bg-primary-50 dark:hover:bg-primary-900/20 rounded disabled:opacity-50"
            title={t('dashboard.queryBuilder.confirmFilter')}
          >
            <Plus className="w-4 h-4" />
          </button>
          <button
            onClick={() => {
              setIsAdding(false);
              setNewLabel('');
              setNewValue('');
            }}
            className="p-1 text-gray-400 hover:text-gray-600"
            title={t('common.cancel')}
          >
            <X className="w-4 h-4" />
          </button>
        </div>
      ) : (
        <button
          onClick={() => setIsAdding(true)}
          disabled={unusedLabels.length === 0}
          className="flex items-center gap-1 text-xs text-primary-600 hover:text-primary-700 disabled:opacity-50 disabled:cursor-not-allowed"
        >
          <Plus className="w-3 h-3" />
          {t('dashboard.queryBuilder.addFilter')}
        </button>
      )}
    </div>
  );
}

// ==================== Group By Selector ====================

interface GroupBySelectorProps {
  labels: string[];
  selected: string[];
  onChange: (labels: string[]) => void;
}

function GroupBySelector({ labels, selected, onChange }: GroupBySelectorProps) {
  const { t } = useTranslation();
  const [isOpen, setIsOpen] = useState(false);

  const toggleLabel = (label: string) => {
    if (selected.includes(label)) {
      onChange(selected.filter((l) => l !== label));
    } else {
      onChange([...selected, label]);
    }
  };

  return (
    <div>
      <label className="block text-xs font-medium text-gray-500 dark:text-gray-400 mb-1">
        {t('dashboard.queryBuilder.groupBy')}
      </label>

      {/* Selected Labels */}
      <div className="flex flex-wrap gap-1 mb-2">
        {selected.map((label) => (
          <span
            key={label}
            className="inline-flex items-center gap-1 px-2 py-0.5 bg-primary-100 dark:bg-primary-900/30 text-primary-700 dark:text-primary-400 text-xs rounded"
          >
            {label}
            <button
              onClick={() => toggleLabel(label)}
              className="hover:text-primary-900 dark:hover:text-primary-200"
              title={t('dashboard.queryBuilder.removeLabel')}
            >
              <X className="w-3 h-3" />
            </button>
          </span>
        ))}
      </div>

      {/* Dropdown */}
      <div className="relative">
        <button
          onClick={() => setIsOpen(!isOpen)}
          className="flex items-center justify-between w-full px-2 py-1.5 text-sm text-left border border-gray-300 rounded-lg hover:bg-gray-50 dark:bg-gray-700 dark:border-gray-600 dark:text-white dark:hover:bg-gray-600"
        >
          <span className="text-gray-500 dark:text-gray-400">
            {selected.length === 0 ? t('dashboard.queryBuilder.selectLabels') : t('dashboard.queryBuilder.numSelected', { num: selected.length })}
          </span>
          <ChevronDown className={`w-4 h-4 transition-transform ${isOpen ? 'rotate-180' : ''}`} />
        </button>

        {isOpen && (
          <div className="absolute z-10 w-full mt-1 bg-white dark:bg-gray-800 border border-gray-200 dark:border-gray-700 rounded-lg shadow-lg max-h-48 overflow-y-auto">
            {labels.map((label) => (
              <button
                key={label}
                onClick={() => toggleLabel(label)}
                className="flex items-center gap-2 w-full px-3 py-2 text-sm text-left hover:bg-gray-50 dark:hover:bg-gray-700"
              >
                <div
                  className={`w-4 h-4 border rounded flex items-center justify-center ${
                    selected.includes(label)
                      ? 'bg-primary-600 border-primary-600'
                      : 'border-gray-300 dark:border-gray-600'
                  }`}
                >
                  {selected.includes(label) && (
                    <svg className="w-3 h-3 text-white" fill="currentColor" viewBox="0 0 12 12">
                      <path d="M10.28 2.28L3.989 8.575 1.695 6.28A1 1 0 00.28 7.695l3 3a1 1 0 001.414 0l7-7A1 1 0 0010.28 2.28z" />
                    </svg>
                  )}
                </div>
                <span className="text-gray-700 dark:text-gray-300">{label}</span>
              </button>
            ))}
          </div>
        )}
      </div>
    </div>
  );
}
