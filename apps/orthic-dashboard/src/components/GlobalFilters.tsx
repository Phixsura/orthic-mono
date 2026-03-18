/**
 * GlobalFilters - Dashboard Filter Bar Component
 *
 * Provides Grafana-style global filter controls for built-in dashboards.
 * Features:
 * - Multi-select dropdowns: Route, API Key, Provider, Model
 * - Single-select dropdown: Status
 * - Time range selector with presets
 * - Auto-refresh interval control
 * - Dynamic options loaded from backend API
 */

import { useState, useEffect, useCallback, useRef, useMemo } from 'react';
import { useTranslation } from 'react-i18next';
import {
  Network,
  Key,
  Server,
  Bot,
  User,
  CheckCircle,
  RefreshCw,
  ChevronDown,
  X,
  Filter,
  RotateCcw,
} from 'lucide-react';
import { cn } from '@/lib/utils';
import { metricsApi } from '@/api/metrics';
import {
  useDashboardFilters,
  TIME_RANGE_PRESETS,
  type StatusFilter,
} from '@/contexts/DashboardFilterContext';
import { TimeRangePicker, type TimeRangeValue } from './TimeRangePicker';

// ==================== Filter Dropdown Component ====================

interface FilterOption {
  value: string;
  label: string;
}

interface MultiSelectDropdownProps {
  label: string;
  icon: React.ReactNode;
  options: FilterOption[];
  selectedValues: string[];
  onChange: (values: string[]) => void;
  loading?: boolean;
  placeholder?: string;
}

function MultiSelectDropdown({
  label,
  icon,
  options,
  selectedValues,
  onChange,
  loading = false,
  placeholder,
}: MultiSelectDropdownProps) {
  const { t } = useTranslation();
  const [isOpen, setIsOpen] = useState(false);
  const [search, setSearch] = useState('');
  const dropdownRef = useRef<HTMLDivElement>(null);

  // Close dropdown on outside click
  useEffect(() => {
    const handleClickOutside = (event: MouseEvent) => {
      if (dropdownRef.current && !dropdownRef.current.contains(event.target as Node)) {
        setIsOpen(false);
      }
    };
    document.addEventListener('mousedown', handleClickOutside);
    return () => document.removeEventListener('mousedown', handleClickOutside);
  }, []);

  const filteredOptions = options.filter(
    (opt) =>
      opt.label.toLowerCase().includes(search.toLowerCase()) ||
      opt.value.toLowerCase().includes(search.toLowerCase())
  );

  const handleToggle = (value: string) => {
    if (selectedValues.includes(value)) {
      onChange(selectedValues.filter((v) => v !== value));
    } else {
      onChange([...selectedValues, value]);
    }
  };

  const handleClear = (e: React.MouseEvent) => {
    e.stopPropagation();
    onChange([]);
  };

  const resolvedPlaceholder = placeholder || t('common.all');
  const displayText =
    selectedValues.length === 0
      ? resolvedPlaceholder
      : selectedValues.length === 1
        ? options.find((o) => o.value === selectedValues[0])?.label || selectedValues[0]
        : t('filters.numSelected', { num: selectedValues.length });

  return (
    <div className="relative" ref={dropdownRef}>
      <button
        onClick={() => setIsOpen(!isOpen)}
        aria-expanded={isOpen}
        aria-haspopup="listbox"
        className={cn(
          'flex items-center gap-2 px-3 py-1.5 text-sm rounded-md border transition-colors min-w-[140px] min-h-[32px] cursor-pointer',
          'bg-white dark:bg-gray-800 border-gray-200 dark:border-gray-600',
          'hover:bg-gray-50 dark:hover:bg-gray-700 hover:border-gray-300 dark:hover:border-gray-500',
          'focus:outline-none focus-visible:ring-2 focus-visible:ring-primary-500/50',
          selectedValues.length > 0 && 'border-primary-500 bg-primary-50 dark:bg-primary-900/20',
          isOpen && 'ring-2 ring-primary-500/30'
        )}
      >
        <span className="text-gray-600 dark:text-gray-400" aria-hidden="true">{icon}</span>
        <span className="flex-1 text-left truncate text-gray-700 dark:text-gray-200">{loading ? t('common.loading') : displayText}</span>
        {selectedValues.length > 0 ? (
          <button
            onClick={handleClear}
            aria-label={t('filters.clearFilter', { label })}
            className="p-1.5 -mr-1 rounded hover:bg-gray-200 dark:hover:bg-gray-600 cursor-pointer min-w-[32px] min-h-[32px] flex items-center justify-center"
          >
            <X className="w-4 h-4 text-gray-500 hover:text-gray-700 dark:text-gray-400 dark:hover:text-gray-300" aria-hidden="true" />
          </button>
        ) : (
          <ChevronDown className={cn('w-3.5 h-3.5 text-gray-400 transition-transform', isOpen && 'rotate-180')} aria-hidden="true" />
        )}
      </button>

      {isOpen && (
        <div className="absolute z-50 top-full left-0 mt-1 min-w-[200px] max-w-[min(90vw,300px)] bg-white dark:bg-gray-800 rounded-lg shadow-lg border border-gray-200 dark:border-gray-600">
          <div className="p-2 border-b border-gray-100 dark:border-gray-600">
            <label className="sr-only" htmlFor={`search-${label}`}>{t('filters.searchLabel', { label })}</label>
            <input
              id={`search-${label}`}
              type="text"
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              placeholder={t('filters.searchPlaceholder', { label })}
              className="w-full px-2 py-1.5 text-sm bg-gray-50 dark:bg-gray-900 text-gray-700 dark:text-gray-200 border border-gray-200 dark:border-gray-600 rounded focus:outline-none focus:ring-2 focus:ring-primary-500/50"
              autoFocus
            />
          </div>
          <div className="max-h-[240px] overflow-y-auto p-1" role="listbox" aria-label={t('filters.labelOptions', { label })}>
            {loading ? (
              <div className="py-4 text-center text-sm text-gray-600 dark:text-gray-400">{t('common.loading')}</div>
            ) : filteredOptions.length === 0 ? (
              <div className="py-4 text-center text-sm text-gray-600 dark:text-gray-400">{t('filters.noOptionsFound')}</div>
            ) : (
              filteredOptions.map((option) => (
                <button
                  key={option.value}
                  onClick={() => handleToggle(option.value)}
                  role="option"
                  aria-selected={selectedValues.includes(option.value)}
                  className={cn(
                    'w-full flex items-center gap-2 px-3 py-1.5 text-sm rounded cursor-pointer min-h-[32px]',
                    'hover:bg-gray-100 dark:hover:bg-gray-600 text-gray-700 dark:text-gray-200',
                    'focus:outline-none focus-visible:ring-2 focus-visible:ring-primary-500/50',
                    selectedValues.includes(option.value) && 'bg-primary-50 dark:bg-primary-900/30'
                  )}
                >
                  <div
                    className={cn(
                      'w-4 h-4 border rounded flex items-center justify-center flex-shrink-0',
                      selectedValues.includes(option.value)
                        ? 'bg-primary-500 border-primary-500'
                        : 'border-gray-400 dark:border-gray-500'
                    )}
                    aria-hidden="true"
                  >
                    {selectedValues.includes(option.value) && (
                      <CheckCircle className="w-3 h-3 text-white" />
                    )}
                  </div>
                  <span className="truncate">{option.label}</span>
                </button>
              ))
            )}
          </div>
        </div>
      )}
    </div>
  );
}

// ==================== Single Select Dropdown ====================

interface SingleSelectDropdownProps {
  label: string;
  icon: React.ReactNode;
  options: FilterOption[];
  value: string;
  onChange: (value: string) => void;
}

function SingleSelectDropdown({
  label: _label,
  icon,
  options,
  value,
  onChange,
}: SingleSelectDropdownProps) {
  const [isOpen, setIsOpen] = useState(false);
  const dropdownRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const handleClickOutside = (event: MouseEvent) => {
      if (dropdownRef.current && !dropdownRef.current.contains(event.target as Node)) {
        setIsOpen(false);
      }
    };
    document.addEventListener('mousedown', handleClickOutside);
    return () => document.removeEventListener('mousedown', handleClickOutside);
  }, []);

  const selectedOption = options.find((o) => o.value === value);

  return (
    <div className="relative" ref={dropdownRef}>
      <button
        onClick={() => setIsOpen(!isOpen)}
        aria-expanded={isOpen}
        aria-haspopup="listbox"
        className={cn(
          'flex items-center gap-2 px-3 py-1.5 text-sm rounded-md border transition-colors min-w-[100px] min-h-[32px] cursor-pointer',
          'bg-white dark:bg-gray-800 border-gray-200 dark:border-gray-600',
          'hover:bg-gray-50 dark:hover:bg-gray-700 hover:border-gray-300 dark:hover:border-gray-500',
          'focus:outline-none focus-visible:ring-2 focus-visible:ring-primary-500/50',
          isOpen && 'ring-2 ring-primary-500/30'
        )}
      >
        <span className="text-gray-600 dark:text-gray-400" aria-hidden="true">{icon}</span>
        <span className="flex-1 text-left text-gray-700 dark:text-gray-200">{selectedOption?.label || value}</span>
        <ChevronDown className={cn('w-3.5 h-3.5 text-gray-400 transition-transform', isOpen && 'rotate-180')} aria-hidden="true" />
      </button>

      {isOpen && (
        <div className="absolute z-50 top-full left-0 mt-1 min-w-[140px] max-w-[min(90vw,200px)] bg-white dark:bg-gray-800 rounded-lg shadow-lg border border-gray-200 dark:border-gray-600 py-1" role="listbox">
          {options.map((option) => (
            <button
              key={option.value}
              onClick={() => {
                onChange(option.value);
                setIsOpen(false);
              }}
              role="option"
              aria-selected={value === option.value}
              className={cn(
                'w-full px-3 py-1.5 text-sm text-left cursor-pointer text-gray-700 dark:text-gray-200 min-h-[32px]',
                'hover:bg-gray-100 dark:hover:bg-gray-600',
                'focus:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-primary-500/50',
                value === option.value && 'text-primary-600 dark:text-primary-400 font-medium bg-primary-50 dark:bg-primary-900/30'
              )}
            >
              {option.label}
            </button>
          ))}
        </div>
      )}
    </div>
  );
}

// ==================== Time Range Helpers ====================

/**
 * Convert timeRangePreset (e.g., '1h', '24h', 'expression') to TimeRangeValue format
 */
function presetToTimeRangeValue(
  preset: string,
  customRange?: { start: Date; end: Date },
  expression?: { from: string; to: string; label?: string }
): TimeRangeValue {
  // Handle complex expression preset
  if (preset === 'expression' && expression) {
    return {
      type: 'relative',
      from: expression.from,
      to: expression.to,
      label: expression.label,
    };
  }

  // Handle absolute custom range
  if (preset === 'custom' && customRange) {
    return {
      type: 'absolute',
      from: customRange.start.toISOString().slice(0, 16),
      to: customRange.end.toISOString().slice(0, 16),
    };
  }

  // Map preset to Grafana-style relative time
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
  const label = TIME_RANGE_PRESETS.find((p) => p.value === preset)?.label;

  return {
    type: 'relative',
    from,
    to: 'now',
    label,
  };
}

/**
 * Convert TimeRangeValue to timeRangePreset format
 */
function timeRangeValueToPreset(value: TimeRangeValue): {
  preset: string;
  customRange?: { start: Date; end: Date };
  expression?: { from: string; to: string; label?: string };
} {
  // Handle absolute type (both from and to are ISO dates)
  if (value.type === 'absolute') {
    return {
      preset: 'custom',
      customRange: {
        start: new Date(value.from),
        end: new Date(value.to),
      },
    };
  }

  // Try to match simple preset pattern: now-Xunit to now
  // Only matches: now-1h, now-7d, now-30m etc. (no rounding, no complex expressions)
  if (value.to === 'now') {
    const match = value.from.match(/^now-(\d+)([mhdwMy])$/);
    if (match) {
      const [, num, unit] = match;
      return { preset: `${num}${unit}` };
    }
  }

  // All other cases: complex expressions (with rounding, multiple offsets, etc.)
  // Examples: now/d, now-1d/d, now-1w/w, now+1d/d, now-1y+1d
  return {
    preset: 'expression',
    expression: {
      from: value.from,
      to: value.to,
      label: value.label,
    },
  };
}

// ==================== Refresh Dropdown ====================

function useRefreshOptions() {
  const { t } = useTranslation();
  return useMemo(() => [
    { value: 0, label: t('filters.refreshOff') },
    { value: 10, label: '10s' },
    { value: 30, label: '30s' },
    { value: 60, label: '1m' },
    { value: 300, label: '5m' },
  ], [t]);
}

interface RefreshDropdownProps {
  value: number;
  onChange: (value: number) => void;
  onRefresh: () => void;
}

function RefreshDropdown({ value, onChange, onRefresh }: RefreshDropdownProps) {
  const { t } = useTranslation();
  const REFRESH_OPTIONS = useRefreshOptions();
  const [isOpen, setIsOpen] = useState(false);
  const dropdownRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const handleClickOutside = (event: MouseEvent) => {
      if (dropdownRef.current && !dropdownRef.current.contains(event.target as Node)) {
        setIsOpen(false);
      }
    };
    document.addEventListener('mousedown', handleClickOutside);
    return () => document.removeEventListener('mousedown', handleClickOutside);
  }, []);

  const selectedOption = REFRESH_OPTIONS.find((o) => o.value === value);

  return (
    <div className="relative flex items-center" ref={dropdownRef}>
      <button
        onClick={() => setIsOpen(!isOpen)}
        aria-expanded={isOpen}
        aria-haspopup="listbox"
        className={cn(
          'flex items-center gap-2 px-3 py-1.5 text-sm rounded-l-md transition-colors cursor-pointer min-h-[32px]',
          'bg-gray-100 dark:bg-gray-700 hover:bg-gray-200 dark:hover:bg-gray-600',
          'focus:outline-none focus-visible:ring-2 focus-visible:ring-primary-500/50',
          'text-gray-700 dark:text-gray-200'
        )}
      >
        <RefreshCw className="w-4 h-4 text-gray-600 dark:text-gray-400" aria-hidden="true" />
        <span>{selectedOption?.label || `${value}s`}</span>
        <ChevronDown className={cn('w-3.5 h-3.5 text-gray-400 transition-transform', isOpen && 'rotate-180')} aria-hidden="true" />
      </button>

      <button
        onClick={onRefresh}
        className={cn(
          'px-3 py-1.5 rounded-r-md transition-colors border-l border-gray-200 dark:border-gray-600 cursor-pointer min-h-[32px]',
          'bg-gray-100 dark:bg-gray-700 hover:bg-gray-200 dark:hover:bg-gray-600',
          'focus:outline-none focus-visible:ring-2 focus-visible:ring-primary-500/50'
        )}
        title={t('filters.refreshNow')}
        aria-label={t('filters.refreshNow')}
      >
        <RefreshCw className="w-4 h-4 text-gray-600 dark:text-gray-400" aria-hidden="true" />
      </button>

      {isOpen && (
        <div className="absolute z-50 top-full right-0 mt-1 min-w-[100px] bg-white dark:bg-gray-800 rounded-lg shadow-lg border border-gray-200 dark:border-gray-600 py-1" role="listbox" aria-label={t('filters.refreshIntervalOptions')}>
          {REFRESH_OPTIONS.map((option) => (
            <button
              key={option.value}
              onClick={() => {
                onChange(option.value);
                setIsOpen(false);
              }}
              role="option"
              aria-selected={value === option.value}
              className={cn(
                'w-full px-4 py-1.5 text-sm text-left cursor-pointer text-gray-700 dark:text-gray-200 min-h-[32px]',
                'hover:bg-gray-100 dark:hover:bg-gray-600',
                'focus:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-primary-500/50',
                value === option.value && 'text-primary-600 dark:text-primary-400 font-medium bg-primary-50 dark:bg-primary-900/30'
              )}
            >
              {option.label}
            </button>
          ))}
        </div>
      )}
    </div>
  );
}

// ==================== Main GlobalFilters Component ====================

function useStatusOptions(): FilterOption[] {
  const { t } = useTranslation();
  return useMemo(() => [
    { value: 'all', label: t('filters.allStatus') },
    { value: 'success', label: t('common.success') },
    { value: 'error', label: t('common.error') },
  ], [t]);
}

export function GlobalFilters() {
  const { t } = useTranslation();
  const STATUS_OPTIONS = useStatusOptions();
  const { filters, setFilter, setFilters, resetFilters, triggerRefresh, timeRange } = useDashboardFilters();

  // Convert context filter to TimeRangePicker format
  const timeRangeValue = useMemo(
    () => presetToTimeRangeValue(filters.timeRangePreset, filters.customTimeRange, filters.timeRangeExpression),
    [filters.timeRangePreset, filters.customTimeRange, filters.timeRangeExpression]
  );

  // Handle TimeRangePicker change
  const handleTimeRangeChange = useCallback(
    (value: TimeRangeValue) => {
      const { preset, customRange, expression } = timeRangeValueToPreset(value);
      if (preset === 'expression' && expression) {
        // Complex expression (e.g., now/d, now-1d/d, now-1w/w)
        setFilters({
          timeRangePreset: 'expression',
          customTimeRange: undefined,
          timeRangeExpression: expression,
        });
      } else if (preset === 'custom' && customRange) {
        // Absolute custom range
        setFilters({
          timeRangePreset: 'custom',
          customTimeRange: customRange,
          timeRangeExpression: undefined,
        });
      } else {
        // Simple preset (e.g., 1h, 7d)
        setFilters({
          timeRangePreset: preset,
          customTimeRange: undefined,
          timeRangeExpression: undefined,
        });
      }
    },
    [setFilters]
  );

  // Dynamic options from backend
  const [routeOptions, setRouteOptions] = useState<FilterOption[]>([]);
  const [apiKeyOptions, setApiKeyOptions] = useState<FilterOption[]>([]);
  const [providerOptions, setProviderOptions] = useState<FilterOption[]>([]);
  const [modelOptions, setModelOptions] = useState<FilterOption[]>([]);
  const [endUserOptions, setEndUserOptions] = useState<FilterOption[]>([]);

  // Loading states
  const [loading, setLoading] = useState({
    routes: false,
    apiKeys: false,
    providers: false,
    models: false,
    endUsers: false,
  });

  // Fetch filter options from backend
  const fetchLabelValues = useCallback(
    async (labelName: string): Promise<string[]> => {
      return await metricsApi.listLabelValues(labelName, timeRange);
    },
    [timeRange]
  );

  // Load all filter options on mount and when time range changes
  useEffect(() => {
    const loadOptions = async () => {
      setLoading({ routes: true, apiKeys: true, providers: true, models: true, endUsers: true });

      const [routes, apiKeys, providers, models, endUsers] = await Promise.all([
        fetchLabelValues('route_id'),
        fetchLabelValues('api_key_id'),
        fetchLabelValues('provider'),
        fetchLabelValues('model'),
        fetchLabelValues('end_user'),
      ]);

      setRouteOptions(routes.map((v) => ({ value: v, label: v })));
      setApiKeyOptions(apiKeys.map((v) => ({ value: v, label: v })));
      setProviderOptions(providers.map((v) => ({ value: v, label: v })));
      setModelOptions(models.map((v) => ({ value: v, label: v })));
      setEndUserOptions(endUsers.map((v) => ({ value: v, label: v })));

      setLoading({ routes: false, apiKeys: false, providers: false, models: false, endUsers: false });
    };

    loadOptions();
  }, [fetchLabelValues]);

  const hasActiveFilters =
    filters.routeIds.length > 0 ||
    filters.apiKeyIds.length > 0 ||
    filters.providers.length > 0 ||
    filters.models.length > 0 ||
    filters.endUsers.length > 0 ||
    filters.status !== 'all';

  return (
    <div
      className="flex items-center gap-3 px-4 h-10 bg-white dark:bg-gray-800 border-b border-gray-100 dark:border-gray-700/50 overflow-x-auto relative z-20"
      role="toolbar"
      aria-label={t('filters.dashboardFilters')}
    >
      {/* Filter Icon - pl-4 aligns with tab content */}
      <div className="flex items-center gap-2 text-gray-500 dark:text-gray-400 mr-2 pl-4 flex-shrink-0">
        <Filter className="w-4 h-4" aria-hidden="true" />
        <span className="text-xs font-medium hidden sm:inline">{t('metrics.filters', 'Filters')}</span>
      </div>

      {/* Route Filter */}
      <div className="flex-shrink-0">
        <MultiSelectDropdown
          label={t('filters.route')}
          icon={<Network className="w-4 h-4" />}
          options={routeOptions}
          selectedValues={filters.routeIds}
          onChange={(values) => setFilter('routeIds', values)}
          loading={loading.routes}
          placeholder={t('filters.allRoutes')}
        />
      </div>

      {/* API Key Filter */}
      <div className="flex-shrink-0">
        <MultiSelectDropdown
          label={t('filters.apiKey')}
          icon={<Key className="w-4 h-4" />}
          options={apiKeyOptions}
          selectedValues={filters.apiKeyIds}
          onChange={(values) => setFilter('apiKeyIds', values)}
          loading={loading.apiKeys}
          placeholder={t('filters.allKeys')}
        />
      </div>

      {/* Provider Filter */}
      <div className="flex-shrink-0">
        <MultiSelectDropdown
          label={t('filters.provider')}
          icon={<Server className="w-4 h-4" />}
          options={providerOptions}
          selectedValues={filters.providers}
          onChange={(values) => setFilter('providers', values)}
          loading={loading.providers}
          placeholder={t('filters.allProviders')}
        />
      </div>

      {/* Model Filter */}
      <div className="flex-shrink-0">
        <MultiSelectDropdown
          label={t('filters.model')}
          icon={<Bot className="w-4 h-4" />}
          options={modelOptions}
          selectedValues={filters.models}
          onChange={(values) => setFilter('models', values)}
          loading={loading.models}
          placeholder={t('filters.allModels')}
        />
      </div>

      {/* End User Filter */}
      {endUserOptions.length > 0 && (
        <div className="flex-shrink-0">
          <MultiSelectDropdown
            label={t('filters.endUser', 'End User')}
            icon={<User className="w-4 h-4" />}
            options={endUserOptions}
            selectedValues={filters.endUsers}
            onChange={(values) => setFilter('endUsers', values)}
            loading={loading.endUsers}
            placeholder={t('filters.allEndUsers', 'All Users')}
          />
        </div>
      )}

      {/* Status Filter */}
      <div className="flex-shrink-0">
        <SingleSelectDropdown
          label={t('filters.status')}
          icon={<CheckCircle className="w-4 h-4" />}
          options={STATUS_OPTIONS}
          value={filters.status}
          onChange={(value) => setFilter('status', value as StatusFilter)}
        />
      </div>

      {/* Spacer */}
      <div className="flex-1" />

      {/* Reset Filters Button */}
      {hasActiveFilters && (
        <button
          onClick={resetFilters}
          className="flex items-center gap-1.5 px-3 py-1.5 text-sm text-gray-600 hover:text-gray-800 dark:text-gray-400 dark:hover:text-gray-200 min-h-[32px] cursor-pointer flex-shrink-0"
          title={t('filters.resetAll')}
          aria-label={t('filters.resetAll')}
        >
          <RotateCcw className="w-4 h-4" aria-hidden="true" />
          <span className="hidden sm:inline">{t('metrics.reset', 'Reset')}</span>
        </button>
      )}

      {/* Time Range - Grafana-style Picker */}
      <div className="flex-shrink-0">
        <TimeRangePicker
          value={timeRangeValue}
          onChange={handleTimeRangeChange}
        />
      </div>

      {/* Refresh */}
      <div className="flex-shrink-0">
        <RefreshDropdown
          value={filters.refreshInterval}
          onChange={(value) => setFilter('refreshInterval', value)}
          onRefresh={triggerRefresh}
        />
      </div>
    </div>
  );
}

export default GlobalFilters;
