import React, { useState, useEffect, useRef } from 'react';
import { Search, X, ChevronDown, Lightbulb } from 'lucide-react';
import { cn } from '@/lib/utils';
import { useTranslation } from 'react-i18next';
import {
  type FilterDimension,
  type FilterItem,
  type RelatedBreakdown,
  DIMENSION_CONFIG,
  MAX_FILTER_SELECTIONS,
} from './utils';

// Cross Filter Component
export function CrossFilter({
  selectedFilters,
  onAddFilter,
  onRemoveFilter,
  onClearAll,
  availableOptions,
}: {
  selectedFilters: FilterItem[];
  onAddFilter: (filter: FilterItem) => void;
  onRemoveFilter: (filter: FilterItem) => void;
  onClearAll: () => void;
  availableOptions: {
    routes: { id: string; name: string }[];
    providers: { id: string; name: string }[];
    apiKeys: { id: string; name: string }[];
    models: { id: string; name: string }[];
  };
}) {
  const { t } = useTranslation();
  const [activeDropdown, setActiveDropdown] = useState<FilterDimension | null>(null);
  const [searchTerm, setSearchTerm] = useState('');
  const dropdownRef = useRef<HTMLDivElement>(null);

  const remainingSlots = MAX_FILTER_SELECTIONS - selectedFilters.length;
  const isMaxReached = remainingSlots <= 0;

  // Close dropdown on outside click
  useEffect(() => {
    const handleClickOutside = (e: MouseEvent) => {
      if (dropdownRef.current && !dropdownRef.current.contains(e.target as Node)) {
        setActiveDropdown(null);
        setSearchTerm('');
      }
    };
    document.addEventListener('mousedown', handleClickOutside);
    return () => document.removeEventListener('mousedown', handleClickOutside);
  }, []);

  const getOptionsForDimension = (dimension: FilterDimension) => {
    const selectedIds = new Set(
      selectedFilters.filter(f => f.dimension === dimension).map(f => f.id)
    );
    let options: { id: string; name: string }[] = [];
    switch (dimension) {
      case 'route':
        options = availableOptions.routes;
        break;
      case 'provider':
        options = availableOptions.providers;
        break;
      case 'api_key':
        options = availableOptions.apiKeys;
        break;
      case 'model':
        options = availableOptions.models;
        break;
    }
    return options
      .filter(opt => !selectedIds.has(opt.id))
      .filter(opt =>
        searchTerm === '' ||
        opt.name.toLowerCase().includes(searchTerm.toLowerCase()) ||
        opt.id.toLowerCase().includes(searchTerm.toLowerCase())
      );
  };

  const dimensions: FilterDimension[] = ['route', 'provider', 'api_key', 'model'];

  return (
    <div className="bg-slate-50 rounded-xl border border-slate-200 p-4 mb-6">
      <div className="flex items-center justify-between mb-3">
        <div className="flex items-center gap-2">
          <Search className="w-4 h-4 text-slate-500" />
          <span className="text-sm font-medium text-slate-700">{t('costs.crossFilter')}</span>
          <span className="text-xs text-slate-400">
            ({t('costs.selected')} {selectedFilters.length}/{MAX_FILTER_SELECTIONS})
          </span>
        </div>
        {selectedFilters.length > 0 && (
          <button
            onClick={onClearAll}
            className="text-xs text-slate-500 hover:text-slate-700 flex items-center gap-1"
          >
            <X className="w-3 h-3" />
            {t('costs.clearFilter')}
          </button>
        )}
      </div>

      {/* Dimension buttons */}
      <div className="flex flex-wrap items-center gap-2" ref={dropdownRef}>
        {dimensions.map((dimension) => {
          const config = DIMENSION_CONFIG[dimension];
          const Icon = config.icon;
          const isActive = activeDropdown === dimension;
          const options = getOptionsForDimension(dimension);
          const hasOptions = options.length > 0;

          return (
            <div key={dimension} className="relative">
              <button
                onClick={() => {
                  if (isMaxReached && !isActive) return;
                  setActiveDropdown(isActive ? null : dimension);
                  setSearchTerm('');
                }}
                disabled={isMaxReached && !isActive}
                className={cn(
                  "flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-medium transition-all",
                  isActive
                    ? "bg-white shadow-md ring-2 ring-offset-1"
                    : isMaxReached
                    ? "bg-slate-100 text-slate-400 cursor-not-allowed"
                    : "bg-white border border-slate-200 hover:border-slate-300 hover:shadow-sm text-slate-600"
                )}
                style={{
                  borderColor: isActive ? config.color : undefined,
                  '--tw-ring-color': isActive ? config.color : undefined,
                } as React.CSSProperties}
              >
                <Icon className="w-3.5 h-3.5" style={{ color: config.color }} />
                <span>{t(config.labelKey)}</span>
                <ChevronDown className={cn("w-3 h-3 transition-transform", isActive && "rotate-180")} />
              </button>

              {/* Dropdown */}
              {isActive && (
                <div className="absolute top-full left-0 mt-1 w-56 bg-white rounded-lg shadow-lg border border-slate-200 z-50 overflow-hidden">
                  {/* Search input */}
                  <div className="p-2 border-b border-slate-100">
                    <input
                      type="text"
                      placeholder={`${t('common.search')} ${t(config.labelKey)}...`}
                      value={searchTerm}
                      onChange={(e) => setSearchTerm(e.target.value)}
                      className="w-full px-2 py-1.5 text-xs border border-slate-200 rounded focus:outline-none focus:ring-1 focus:ring-indigo-500"
                      autoFocus
                    />
                  </div>
                  {/* Options list */}
                  <div className="max-h-48 overflow-y-auto">
                    {hasOptions ? (
                      options.slice(0, 20).map((opt) => (
                        <button
                          key={opt.id}
                          onClick={() => {
                            onAddFilter({ dimension, id: opt.id, name: opt.name });
                            setActiveDropdown(null);
                            setSearchTerm('');
                          }}
                          className="w-full text-left px-3 py-2 text-xs hover:bg-slate-50 flex items-center gap-2 transition-colors"
                        >
                          <div
                            className="w-2 h-2 rounded-full"
                            style={{ backgroundColor: config.color }}
                          />
                          <span className="truncate flex-1">{opt.name}</span>
                        </button>
                      ))
                    ) : (
                      <div className="px-3 py-4 text-xs text-slate-400 text-center">
                        {searchTerm ? t('costs.noMatch') : t('costs.noOptions')}
                      </div>
                    )}
                  </div>
                </div>
              )}
            </div>
          );
        })}

        {/* Selected filter chips */}
        {selectedFilters.map((filter) => {
          const config = DIMENSION_CONFIG[filter.dimension];
          const Icon = config.icon;
          return (
            <div
              key={`${filter.dimension}-${filter.id}`}
              className="flex items-center gap-1.5 px-2.5 py-1.5 rounded-full text-xs font-medium text-white"
              style={{ backgroundColor: config.color }}
            >
              <Icon className="w-3 h-3" />
              <span className="max-w-24 truncate">{filter.name}</span>
              <button
                onClick={() => onRemoveFilter(filter)}
                className="ml-0.5 hover:bg-white/20 rounded-full p-0.5"
              >
                <X className="w-3 h-3" />
              </button>
            </div>
          );
        })}
      </div>

      {/* Hint text */}
      {selectedFilters.length === 0 && (
        <p className="text-xs text-slate-400 mt-2">
          {t('costs.crossFilterHint', { max: MAX_FILTER_SELECTIONS })}
        </p>
      )}
    </div>
  );
}

// Cross Filter Results Panel - shows detailed analysis when filters are applied
export function CrossFilterResults({
  selectedFilters,
  filteredCost,
  totalCost,
  relatedBreakdowns,
  formatDollars: formatDollarsFn,
}: {
  selectedFilters: FilterItem[];
  filteredCost: number;
  totalCost: number;
  relatedBreakdowns: RelatedBreakdown[];
  formatDollars: (n: number) => string;
}) {
  const { t } = useTranslation();
  if (selectedFilters.length === 0 || relatedBreakdowns.length === 0) return null;

  const percentage = totalCost > 0 ? (filteredCost / totalCost) * 100 : 0;

  return (
    <div className="bg-gradient-to-br from-slate-50 to-indigo-50/30 rounded-xl border border-indigo-100 p-4 mb-6">
      {/* Header with summary */}
      <div className="flex items-center justify-between mb-4">
        <div className="flex items-center gap-2">
          <Lightbulb className="w-4 h-4 text-indigo-600" />
          <span className="text-sm font-semibold text-slate-700">{t('costs.correlatedDimensionAnalysis')}</span>
        </div>
        <div className="flex items-center gap-3 text-xs">
          <span className="text-slate-500">
            {t('costs.filterRatio')}: <span className="font-semibold text-indigo-600">{percentage.toFixed(1)}%</span>
          </span>
          <div className="w-20 bg-slate-200 rounded-full h-1.5">
            <div
              className="h-1.5 rounded-full bg-indigo-500 transition-all"
              style={{ width: `${Math.min(percentage, 100)}%` }}
            />
          </div>
        </div>
      </div>

      {/* Related Breakdowns */}
      <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
        {relatedBreakdowns.map((breakdown) => {
          const config = DIMENSION_CONFIG[breakdown.dimension];
          const Icon = config.icon;
          return (
            <div key={breakdown.dimension} className="bg-white rounded-lg p-3 border border-slate-200">
              <div className="flex items-center gap-2 mb-3">
                <Icon className="w-3.5 h-3.5" style={{ color: config.color }} />
                <span className="text-xs font-medium text-slate-600">{t(config.labelKey)} {t('costs.distribution')}</span>
              </div>
              <div className="space-y-2">
                {breakdown.items.slice(0, 5).map((item, idx) => (
                  <div key={item.id} className="flex items-center gap-2">
                    <div
                      className="w-1.5 h-1.5 rounded-full flex-shrink-0"
                      style={{ backgroundColor: config.color, opacity: 1 - idx * 0.15 }}
                    />
                    <span className="text-xs text-slate-600 truncate flex-1" title={item.name}>
                      {item.name}
                    </span>
                    <span className="text-xs text-slate-500 w-10 text-right">{item.share.toFixed(0)}%</span>
                    <span className="text-xs font-medium text-slate-700 w-16 text-right">
                      {formatDollarsFn(item.cost)}
                    </span>
                  </div>
                ))}
                {breakdown.items.length > 5 && (
                  <div className="text-xs text-slate-400 text-center pt-1">
                    +{breakdown.items.length - 5} {t('costs.more')}
                  </div>
                )}
                {breakdown.items.length === 0 && (
                  <div className="text-xs text-slate-400 text-center py-2">{t('costs.noData')}</div>
                )}
              </div>
            </div>
          );
        })}
      </div>
    </div>
  );
}
