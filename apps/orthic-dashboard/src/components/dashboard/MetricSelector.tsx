/**
 * MetricSelector - Sidebar component for selecting metrics
 *
 * Features:
 * - Search/filter metrics
 * - Group by category
 * - Show metric type badges
 * - Display descriptions on hover
 */

import { useState, useMemo } from 'react';
import { useTranslation } from 'react-i18next';
import { Search, ChevronDown, ChevronRight } from 'lucide-react';
import { useMetricsRegistry, CATEGORY_ICONS, CATEGORY_ORDER } from '@/hooks/useMetricsRegistry';
import type { MetricInfo, MetricCategory } from '@/api/metrics';

interface MetricSelectorProps {
  selectedMetric: string | null;
  onSelect: (metric: MetricInfo) => void;
  className?: string;
}

const TYPE_COLORS: Record<string, string> = {
  counter: 'bg-blue-100 text-blue-700 dark:bg-blue-900/30 dark:text-blue-400',
  gauge: 'bg-green-100 text-green-700 dark:bg-green-900/30 dark:text-green-400',
  histogram: 'bg-purple-100 text-purple-700 dark:bg-purple-900/30 dark:text-purple-400',
  summary: 'bg-orange-100 text-orange-700 dark:bg-orange-900/30 dark:text-orange-400',
};

export function MetricSelector({ selectedMetric, onSelect, className = '' }: MetricSelectorProps) {
  const { t } = useTranslation();
  const { data: registry, isLoading } = useMetricsRegistry();
  const [searchQuery, setSearchQuery] = useState('');
  const [expandedCategories, setExpandedCategories] = useState<Set<MetricCategory>>(
    new Set(['core'])
  );
  const [hoveredMetric, setHoveredMetric] = useState<string | null>(null);

  // Group and filter metrics
  const groupedMetrics = useMemo(() => {
    if (!registry?.metrics) return new Map<MetricCategory, MetricInfo[]>();

    const filtered = searchQuery
      ? registry.metrics.filter(
          (m) =>
            m.name.toLowerCase().includes(searchQuery.toLowerCase()) ||
            m.display_name.toLowerCase().includes(searchQuery.toLowerCase()) ||
            m.description.toLowerCase().includes(searchQuery.toLowerCase())
        )
      : registry.metrics;

    const groups = new Map<MetricCategory, MetricInfo[]>();
    for (const category of CATEGORY_ORDER) {
      const categoryMetrics = filtered.filter((m) => m.category === category);
      if (categoryMetrics.length > 0) {
        groups.set(category, categoryMetrics);
      }
    }

    return groups;
  }, [registry?.metrics, searchQuery]);

  const toggleCategory = (category: MetricCategory) => {
    setExpandedCategories((prev) => {
      const next = new Set(prev);
      if (next.has(category)) {
        next.delete(category);
      } else {
        next.add(category);
      }
      return next;
    });
  };

  if (isLoading) {
    return (
      <div className={`${className} flex items-center justify-center py-8`}>
        <div className="animate-spin rounded-full h-6 w-6 border-2 border-primary-600 border-t-transparent" />
      </div>
    );
  }

  return (
    <div className={`flex flex-col h-full ${className}`}>
      {/* Search */}
      <div className="p-3 border-b border-gray-200 dark:border-gray-700">
        <div className="relative">
          <Search className="absolute left-3 top-1/2 -translate-y-1/2 w-4 h-4 text-gray-400" />
          <input
            type="text"
            value={searchQuery}
            onChange={(e) => setSearchQuery(e.target.value)}
            placeholder={t('dashboard.searchMetrics')}
            className="w-full pl-9 pr-3 py-2 text-sm border border-gray-300 rounded-lg focus:ring-2 focus:ring-primary-500 focus:border-primary-500 dark:bg-gray-700 dark:border-gray-600 dark:text-white dark:placeholder-gray-400"
          />
        </div>
      </div>

      {/* Metric List */}
      <div className="flex-1 overflow-y-auto">
        {groupedMetrics.size === 0 ? (
          <div className="p-4 text-center text-sm text-gray-500 dark:text-gray-400">
            No metrics found
          </div>
        ) : (
          Array.from(groupedMetrics.entries()).map(([category, metrics]) => {
            const categoryInfo = registry?.categories.find((c) => c.id === category);
            const isExpanded = expandedCategories.has(category);

            return (
              <div key={category} className="border-b border-gray-100 dark:border-gray-700/50">
                {/* Category Header */}
                <button
                  onClick={() => toggleCategory(category)}
                  className="w-full flex items-center gap-2 px-3 py-2 text-sm font-medium text-gray-700 dark:text-gray-300 hover:bg-gray-50 dark:hover:bg-gray-800"
                >
                  {isExpanded ? (
                    <ChevronDown className="w-4 h-4 text-gray-400" />
                  ) : (
                    <ChevronRight className="w-4 h-4 text-gray-400" />
                  )}
                  <span className="mr-1">{CATEGORY_ICONS[category]}</span>
                  <span>{categoryInfo?.name || category}</span>
                  <span className="ml-auto text-xs text-gray-400">{metrics.length}</span>
                </button>

                {/* Metrics */}
                {isExpanded && (
                  <div className="pb-1">
                    {metrics.map((metric) => (
                      <div
                        key={metric.name}
                        className="relative"
                        onMouseEnter={() => setHoveredMetric(metric.name)}
                        onMouseLeave={() => setHoveredMetric(null)}
                      >
                        <button
                          onClick={() => onSelect(metric)}
                          className={`w-full flex items-center gap-2 px-3 py-1.5 text-sm text-left hover:bg-gray-50 dark:hover:bg-gray-800 ${
                            selectedMetric === metric.name
                              ? 'bg-primary-50 dark:bg-primary-900/20 text-primary-700 dark:text-primary-400'
                              : 'text-gray-600 dark:text-gray-400'
                          }`}
                        >
                          <div className="w-3 h-3 flex items-center justify-center ml-5">
                            {selectedMetric === metric.name ? (
                              <div className="w-2 h-2 rounded-full bg-primary-600" />
                            ) : (
                              <div className="w-2 h-2 rounded-full border border-gray-300 dark:border-gray-600" />
                            )}
                          </div>
                          <span className="flex-1 truncate">{metric.display_name}</span>
                          <span
                            className={`px-1.5 py-0.5 text-xs font-medium rounded ${
                              TYPE_COLORS[metric.metric_type]
                            }`}
                          >
                            {metric.metric_type.slice(0, 1).toUpperCase()}
                          </span>
                        </button>

                        {/* Tooltip */}
                        {hoveredMetric === metric.name && (
                          <div className="absolute left-full top-0 ml-2 z-50 w-64 p-3 bg-white dark:bg-gray-800 rounded-lg shadow-lg border border-gray-200 dark:border-gray-700">
                            <div className="text-sm font-medium text-gray-900 dark:text-white mb-1">
                              {metric.display_name}
                            </div>
                            <div className="text-xs text-gray-500 dark:text-gray-400 mb-2">
                              {metric.name}
                            </div>
                            <p className="text-xs text-gray-600 dark:text-gray-300 mb-2">
                              {metric.description}
                            </p>
                            <div className="flex flex-wrap gap-1">
                              <span
                                className={`px-1.5 py-0.5 text-xs font-medium rounded ${
                                  TYPE_COLORS[metric.metric_type]
                                }`}
                              >
                                {metric.metric_type}
                              </span>
                              {metric.labels.slice(0, 3).map((label) => (
                                <span
                                  key={label}
                                  className="px-1.5 py-0.5 text-xs bg-gray-100 dark:bg-gray-700 text-gray-600 dark:text-gray-300 rounded"
                                >
                                  {label}
                                </span>
                              ))}
                              {metric.labels.length > 3 && (
                                <span className="px-1.5 py-0.5 text-xs text-gray-400">
                                  +{metric.labels.length - 3} more
                                </span>
                              )}
                            </div>
                          </div>
                        )}
                      </div>
                    ))}
                  </div>
                )}
              </div>
            );
          })
        )}
      </div>

      {/* Footer */}
      <div className="p-3 border-t border-gray-200 dark:border-gray-700 text-xs text-gray-500 dark:text-gray-400">
        {registry?.total || 0} metrics available
      </div>
    </div>
  );
}
