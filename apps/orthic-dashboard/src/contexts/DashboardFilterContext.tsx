/**
 * DashboardFilterContext - Global Filter State for Dashboards
 *
 * Provides Grafana-style global filters that apply to all panels in built-in dashboards.
 * Features:
 * - Multi-select filters: Route, API Key, Provider, Model
 * - Single-select filters: Status
 * - Time range with auto-calculated step
 * - URL state persistence for sharing
 * - Dynamic filter options from backend API
 */

import {
  createContext,
  useContext,
  useState,
  useCallback,
  useEffect,
  useMemo,
  type ReactNode,
} from 'react';
import { useSearchParams } from 'react-router-dom';
import type { TimeRange, StepSize } from '@/api/metrics';

// ==================== Types ====================

export type StatusFilter = 'all' | 'success' | 'error';

export interface TimeRangePreset {
  value: string;
  label: string;
  /** Duration in milliseconds */
  durationMs: number;
}

export const TIME_RANGE_PRESETS: TimeRangePreset[] = [
  { value: '15m', label: 'Last 15 minutes', durationMs: 15 * 60 * 1000 },
  { value: '1h', label: 'Last 1 hour', durationMs: 60 * 60 * 1000 },
  { value: '6h', label: 'Last 6 hours', durationMs: 6 * 60 * 60 * 1000 },
  { value: '24h', label: 'Last 24 hours', durationMs: 24 * 60 * 60 * 1000 },
  { value: '7d', label: 'Last 7 days', durationMs: 7 * 24 * 60 * 60 * 1000 },
  { value: '30d', label: 'Last 30 days', durationMs: 30 * 24 * 60 * 60 * 1000 },
];

export interface GlobalFilters {
  /** Selected route IDs (multi-select) */
  routeIds: string[];
  /** Selected API key IDs (multi-select) */
  apiKeyIds: string[];
  /** Selected providers (multi-select) */
  providers: string[];
  /** Selected models (multi-select) */
  models: string[];
  /** Selected end users (multi-select) */
  endUsers: string[];
  /** Status filter (single-select) */
  status: StatusFilter;
  /** Time range preset (e.g., '1h', '24h', 'expression') */
  timeRangePreset: string;
  /** Custom time range (when preset is 'custom') */
  customTimeRange?: {
    start: Date;
    end: Date;
  };
  /** Complex time expression (when preset is 'expression') */
  timeRangeExpression?: {
    from: string;
    to: string;
    label?: string;
  };
  /** Auto-refresh interval in seconds (0 = off) */
  refreshInterval: number;
}

/**
 * Drilldown configuration for chart interactions
 */
export interface DrilldownAction {
  /** Filters to apply (merged with existing) */
  filters?: Partial<GlobalFilters>;
  /** Target tab to navigate to */
  targetTab?: 'overview' | 'traffic' | 'performance' | 'costs' | 'security' | 'end-users';
}

export interface DashboardFilterContextValue {
  /** Current filter state */
  filters: GlobalFilters;
  /** Update specific filter */
  setFilter: <K extends keyof GlobalFilters>(key: K, value: GlobalFilters[K]) => void;
  /** Update multiple filters at once */
  setFilters: (updates: Partial<GlobalFilters>) => void;
  /** Reset all filters to defaults */
  resetFilters: () => void;
  /** Computed time range for API queries */
  timeRange: TimeRange;
  /** Auto-calculated step based on time range */
  step: StepSize;
  /** Convert filters to metrics API format */
  toMetricsFilters: () => Record<string, string | string[] | undefined>;
  /** Manually trigger refresh */
  triggerRefresh: () => void;
  /** Refresh counter (increment triggers re-fetch) */
  refreshCounter: number;
  /** Execute drilldown action (set filters + optional tab change) */
  executeDrilldown: (action: DrilldownAction) => void;
  /** Callback for tab change (set by parent component) */
  onTabChange?: (tab: string) => void;
  /** Register tab change handler */
  setTabChangeHandler: (handler: ((tab: string) => void) | undefined) => void;
}

// ==================== Default Values ====================

const DEFAULT_FILTERS: GlobalFilters = {
  routeIds: [],
  apiKeyIds: [],
  providers: [],
  models: [],
  endUsers: [],
  status: 'all',
  timeRangePreset: '1h',
  refreshInterval: 30,
};

// ==================== Auto Step Calculation ====================

/**
 * Calculate appropriate step based on time range duration
 * Aims for ~100-200 data points for good visualization density
 */
function calculateStep(durationMs: number): StepSize {
  const seconds = durationMs / 1000;
  const minutes = seconds / 60;
  const hours = minutes / 60;
  const days = hours / 24;

  if (minutes <= 15) return '30s';
  if (hours <= 1) return '30s';
  if (hours <= 6) return '1m';
  if (hours <= 24) return '5m';
  if (days <= 7) return '1h';
  if (days <= 30) return '6h';
  return '1d';
}

/**
 * Get time range from preset value
 */
function getTimeRangeFromPreset(
  preset: string,
  customRange?: { start: Date; end: Date },
  expression?: { from: string; to: string }
): TimeRange {
  // Handle complex expression (Grafana-style)
  if (preset === 'expression' && expression) {
    return {
      start: expression.from,
      end: expression.to,
    };
  }

  // Handle absolute custom range
  if (preset === 'custom' && customRange) {
    return {
      start: customRange.start.toISOString(),
      end: customRange.end.toISOString(),
    };
  }

  // Use relative time format for backend
  return {
    start: `now-${preset}`,
    end: 'now',
  };
}

/**
 * Parse a Grafana-style relative time expression to a Date
 */
function parseRelativeTimeExpr(expr: string): Date {
  if (expr === 'now') return new Date();

  // Handle absolute date/datetime strings
  if (/^\d{4}-\d{2}-\d{2}/.test(expr)) {
    const parsed = new Date(expr);
    if (!isNaN(parsed.getTime())) return parsed;
  }

  const date = new Date();

  // Extract rounding unit if present (e.g., /d, /w, /M, /Q, /y)
  const roundingMatch = expr.match(/\/([dwMyQ])$/);
  const roundingUnit = roundingMatch ? roundingMatch[1] : null;
  const exprWithoutRounding = roundingUnit ? expr.slice(0, -2) : expr;

  // Parse all offset operations
  if (exprWithoutRounding.startsWith('now')) {
    const offsetPart = exprWithoutRounding.slice(3);
    const offsetRegex = /([+-])(\d+)([mhdwMyQ])/g;
    let match;

    while ((match = offsetRegex.exec(offsetPart)) !== null) {
      const [, sign, numStr, unit] = match;
      const num = parseInt(numStr, 10);
      const multiplier = sign === '+' ? 1 : -1;

      switch (unit) {
        case 'm':
          date.setMinutes(date.getMinutes() + num * multiplier);
          break;
        case 'h':
          date.setHours(date.getHours() + num * multiplier);
          break;
        case 'd':
          date.setDate(date.getDate() + num * multiplier);
          break;
        case 'w':
          date.setDate(date.getDate() + num * 7 * multiplier);
          break;
        case 'M':
          date.setMonth(date.getMonth() + num * multiplier);
          break;
        case 'Q':
          date.setMonth(date.getMonth() + num * 3 * multiplier);
          break;
        case 'y':
          date.setFullYear(date.getFullYear() + num * multiplier);
          break;
      }
    }
  }

  // Apply rounding
  if (roundingUnit) {
    switch (roundingUnit) {
      case 'd':
        date.setHours(0, 0, 0, 0);
        break;
      case 'w': {
        const dayOfWeek = date.getDay();
        const diff = dayOfWeek === 0 ? 6 : dayOfWeek - 1;
        date.setDate(date.getDate() - diff);
        date.setHours(0, 0, 0, 0);
        break;
      }
      case 'M':
        date.setDate(1);
        date.setHours(0, 0, 0, 0);
        break;
      case 'Q': {
        const quarter = Math.floor(date.getMonth() / 3);
        date.setMonth(quarter * 3, 1);
        date.setHours(0, 0, 0, 0);
        break;
      }
      case 'y':
        date.setMonth(0, 1);
        date.setHours(0, 0, 0, 0);
        break;
    }
  }

  return date;
}

/**
 * Get duration in milliseconds from preset
 */
function getDurationFromPreset(
  preset: string,
  customRange?: { start: Date; end: Date },
  expression?: { from: string; to: string }
): number {
  // Handle complex expression
  if (preset === 'expression' && expression) {
    const from = parseRelativeTimeExpr(expression.from);
    const to = parseRelativeTimeExpr(expression.to);
    return Math.abs(to.getTime() - from.getTime());
  }

  if (preset === 'custom' && customRange) {
    return customRange.end.getTime() - customRange.start.getTime();
  }

  const found = TIME_RANGE_PRESETS.find((p) => p.value === preset);
  return found?.durationMs ?? 60 * 60 * 1000; // Default 1h
}

// ==================== URL Serialization ====================

function serializeFilters(filters: GlobalFilters): URLSearchParams {
  const params = new URLSearchParams();

  if (filters.routeIds.length > 0) {
    params.set('route', filters.routeIds.join(','));
  }
  if (filters.apiKeyIds.length > 0) {
    params.set('key', filters.apiKeyIds.join(','));
  }
  if (filters.providers.length > 0) {
    params.set('provider', filters.providers.join(','));
  }
  if (filters.models.length > 0) {
    params.set('model', filters.models.join(','));
  }
  if (filters.endUsers.length > 0) {
    params.set('end_user', filters.endUsers.join(','));
  }
  if (filters.status !== 'all') {
    params.set('status', filters.status);
  }
  if (filters.timeRangePreset !== '1h') {
    params.set('time', filters.timeRangePreset);
  }
  if (filters.refreshInterval !== 30) {
    params.set('refresh', String(filters.refreshInterval));
  }

  return params;
}

function deserializeFilters(params: URLSearchParams): Partial<GlobalFilters> {
  const filters: Partial<GlobalFilters> = {};

  const route = params.get('route');
  if (route) filters.routeIds = route.split(',').filter(Boolean);

  const key = params.get('key');
  if (key) filters.apiKeyIds = key.split(',').filter(Boolean);

  const provider = params.get('provider');
  if (provider) filters.providers = provider.split(',').filter(Boolean);

  const model = params.get('model');
  if (model) filters.models = model.split(',').filter(Boolean);

  const endUser = params.get('end_user');
  if (endUser) filters.endUsers = endUser.split(',').filter(Boolean);

  const status = params.get('status');
  if (status === 'success' || status === 'error') filters.status = status;

  const time = params.get('time');
  if (time) filters.timeRangePreset = time;

  const refresh = params.get('refresh');
  if (refresh) filters.refreshInterval = parseInt(refresh, 10) || 30;

  return filters;
}

// ==================== Context ====================

const DashboardFilterContext = createContext<DashboardFilterContextValue | null>(null);

export function useDashboardFilters(): DashboardFilterContextValue {
  const context = useContext(DashboardFilterContext);
  if (!context) {
    throw new Error('useDashboardFilters must be used within DashboardFilterProvider');
  }
  return context;
}

// ==================== Provider ====================

interface DashboardFilterProviderProps {
  children: ReactNode;
  /** Enable URL state persistence */
  persistToUrl?: boolean;
}

export function DashboardFilterProvider({
  children,
  persistToUrl = true,
}: DashboardFilterProviderProps) {
  const [searchParams, setSearchParams] = useSearchParams();
  const [refreshCounter, setRefreshCounter] = useState(0);
  const [tabChangeHandler, setTabChangeHandler] = useState<((tab: string) => void) | undefined>();

  // Initialize filters from URL if persistence is enabled
  const [filters, setFiltersState] = useState<GlobalFilters>(() => {
    if (persistToUrl) {
      const fromUrl = deserializeFilters(searchParams);
      return { ...DEFAULT_FILTERS, ...fromUrl };
    }
    return DEFAULT_FILTERS;
  });

  // Sync filters to URL when they change
  useEffect(() => {
    if (persistToUrl) {
      const newParams = serializeFilters(filters);
      // Only update if params actually changed to avoid infinite loops
      const currentParams = searchParams.toString();
      const newParamsStr = newParams.toString();
      if (currentParams !== newParamsStr) {
        setSearchParams(newParams, { replace: true });
      }
    }
  }, [filters, persistToUrl, searchParams, setSearchParams]);

  // Auto-refresh timer - pauses when page is hidden (Page Visibility API)
  useEffect(() => {
    if (filters.refreshInterval > 0) {
      const interval = setInterval(() => {
        if (!document.hidden) {
          setRefreshCounter((c) => c + 1);
        }
      }, filters.refreshInterval * 1000);
      return () => clearInterval(interval);
    }
  }, [filters.refreshInterval]);

  // Computed time range
  const timeRange = useMemo(
    () => getTimeRangeFromPreset(filters.timeRangePreset, filters.customTimeRange, filters.timeRangeExpression),
    [filters.timeRangePreset, filters.customTimeRange, filters.timeRangeExpression]
  );

  // Computed step
  const step = useMemo(
    () => calculateStep(getDurationFromPreset(filters.timeRangePreset, filters.customTimeRange, filters.timeRangeExpression)),
    [filters.timeRangePreset, filters.customTimeRange, filters.timeRangeExpression]
  );

  // Set single filter
  const setFilter = useCallback(
    <K extends keyof GlobalFilters>(key: K, value: GlobalFilters[K]) => {
      setFiltersState((prev) => ({ ...prev, [key]: value }));
    },
    []
  );

  // Set multiple filters
  const setFilters = useCallback((updates: Partial<GlobalFilters>) => {
    setFiltersState((prev) => ({ ...prev, ...updates }));
  }, []);

  // Reset filters
  const resetFilters = useCallback(() => {
    setFiltersState(DEFAULT_FILTERS);
  }, []);

  // Convert to metrics API format
  const toMetricsFilters = useCallback((): Record<string, string | string[] | undefined> => {
    const result: Record<string, string | string[] | undefined> = {};

    if (filters.routeIds.length > 0) {
      result.route_id = filters.routeIds;
    }
    if (filters.apiKeyIds.length > 0) {
      result.api_key_id = filters.apiKeyIds;
    }
    if (filters.providers.length > 0) {
      result.provider = filters.providers;
    }
    if (filters.models.length > 0) {
      result.model = filters.models;
    }
    if (filters.endUsers.length > 0) {
      result.end_user = filters.endUsers;
    }
    if (filters.status !== 'all') {
      result.status = filters.status;
    }

    return result;
  }, [filters]);

  // Manual refresh trigger
  const triggerRefresh = useCallback(() => {
    setRefreshCounter((c) => c + 1);
  }, []);

  // Execute drilldown action (set filters and optionally change tab)
  const executeDrilldown = useCallback((action: DrilldownAction) => {
    // Update filters if provided
    if (action.filters) {
      setFiltersState((prev) => ({ ...prev, ...action.filters }));
    }

    // Trigger tab change if handler is registered and target tab is specified
    if (action.targetTab && tabChangeHandler) {
      tabChangeHandler(action.targetTab);
    }

    // Trigger refresh to update panels
    setRefreshCounter((c) => c + 1);
  }, [tabChangeHandler]);

  // Register tab change handler
  const registerTabChangeHandler = useCallback((handler: ((tab: string) => void) | undefined) => {
    setTabChangeHandler(() => handler);
  }, []);

  const value: DashboardFilterContextValue = useMemo(
    () => ({
      filters,
      setFilter,
      setFilters,
      resetFilters,
      timeRange,
      step,
      toMetricsFilters,
      triggerRefresh,
      refreshCounter,
      executeDrilldown,
      onTabChange: tabChangeHandler,
      setTabChangeHandler: registerTabChangeHandler,
    }),
    [filters, setFilter, setFilters, resetFilters, timeRange, step, toMetricsFilters, triggerRefresh, refreshCounter, executeDrilldown, tabChangeHandler, registerTabChangeHandler]
  );

  return (
    <DashboardFilterContext.Provider value={value}>{children}</DashboardFilterContext.Provider>
  );
}

// ==================== Hook for merging panel filters with global filters ====================

/**
 * Merge panel-specific filters with global filters
 * Panel filters take precedence over global filters
 */
export function useMergedFilters(panelFilters?: Record<string, string | string[]>) {
  const { toMetricsFilters, timeRange, step } = useDashboardFilters();

  return useMemo(() => {
    const globalFilters = toMetricsFilters();
    return {
      filters: { ...globalFilters, ...panelFilters },
      timeRange,
      step,
    };
  }, [toMetricsFilters, panelFilters, timeRange, step]);
}
