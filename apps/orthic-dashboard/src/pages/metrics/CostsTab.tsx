import { useState, useMemo, useCallback } from 'react';
import { useQuery } from '@tanstack/react-query';
import {
  LineChart, Line, XAxis, YAxis, CartesianGrid,
  Tooltip as RechartsTooltip, ResponsiveContainer,
} from 'recharts';
import {
  DollarSign, Zap, TrendingUp, TrendingDown,
  Server, Key, Network, Cpu,
  AlertTriangle, Target, Lightbulb, PiggyBank, Calendar,
  ArrowUpRight, ArrowDownRight, Database, Clock, Sparkles,
  CheckCircle, Info, BarChart3, Search,
} from 'lucide-react';
import { usageApi, apiKeysApi, routesApi } from '@/api/console';
import { cn } from '@/lib/utils';
import { DemoMetrics } from '@/hooks/useDemoMetrics';
import { getTimezone, getDateLocale } from '@/i18n';
import { useTranslation } from 'react-i18next';

import {
  type TimeRange,
  type FilterItem,
  type RelatedBreakdown,
  type TrendModalData,
  COLORS,
  PIE_COLORS,
  tooltipStyle,
  MAX_FILTER_SELECTIONS,
  getDateRange,
  getPreviousDateRange,
  getBucketSize,
  microCentsToDollars,
  formatDollars,
  formatCompactNumber,
  formatPercent,
  formatXAxisTime,
  inferProviderFromModel,
} from './costs';

import {
  CollapsibleSection,
  MetricCard,
  ChartCard,
  ComparisonCard,
  Sparkline,
  CrossFilter,
  CrossFilterResults,
  TrendModal,
  EnhancedItemRow,
} from './costs';

// --- Types ---

interface CostsTabProps {
  timeRange: TimeRange;
  includeSynthetic: boolean;
  customStartDate?: Date;
  customEndDate?: Date;
  isDemo?: boolean;
  demoData?: DemoMetrics;
}


// --- Main Component ---

export function CostsTab({
  timeRange,
  includeSynthetic,
  customStartDate,
  customEndDate,
  isDemo = false,
  demoData,
}: CostsTabProps) {

  const { t } = useTranslation();

  // State for expanded items (cross-analysis)
  const [expandedRoutes, setExpandedRoutes] = useState<Set<string>>(new Set());
  const [expandedProviders, setExpandedProviders] = useState<Set<string>>(new Set());
  const [expandedApiKeys, setExpandedApiKeys] = useState<Set<string>>(new Set());

  // State for trend detail modal
  const [trendModalData, setTrendModalData] = useState<TrendModalData | null>(null);

  // State for cross-filtering
  const [selectedFilters, setSelectedFilters] = useState<FilterItem[]>([]);

  const addFilter = useCallback((filter: FilterItem) => {
    setSelectedFilters(prev => {
      if (prev.length >= MAX_FILTER_SELECTIONS) return prev;
      if (prev.some(f => f.dimension === filter.dimension && f.id === filter.id)) return prev;
      return [...prev, filter];
    });
  }, []);

  const removeFilter = useCallback((filter: FilterItem) => {
    setSelectedFilters(prev =>
      prev.filter(f => !(f.dimension === filter.dimension && f.id === filter.id))
    );
  }, []);

  const clearAllFilters = useCallback(() => {
    setSelectedFilters([]);
  }, []);

  const toggleRouteExpand = (routeId: string) => {
    setExpandedRoutes(prev => {
      const next = new Set(prev);
      if (next.has(routeId)) { next.delete(routeId); } else { next.add(routeId); }
      return next;
    });
  };

  const toggleProviderExpand = (providerId: string) => {
    setExpandedProviders(prev => {
      const next = new Set(prev);
      if (next.has(providerId)) { next.delete(providerId); } else { next.add(providerId); }
      return next;
    });
  };

  const toggleApiKeyExpand = (keyId: string) => {
    setExpandedApiKeys(prev => {
      const next = new Set(prev);
      if (next.has(keyId)) { next.delete(keyId); } else { next.add(keyId); }
      return next;
    });
  };

  const openTrendModal = useCallback((name: string, trend: number[], color: string, changePct?: number, prevTrend?: number[]) => {
    setTrendModalData({ name, trend, prevTrend, color, changePct, timeRange });
  }, [timeRange]);

  const closeTrendModal = useCallback(() => {
    setTrendModalData(null);
  }, []);

  // Date ranges
  const dateRange = useMemo(
    () => getDateRange(timeRange, customStartDate, customEndDate),
    [timeRange, customStartDate, customEndDate]
  );
  const prevDateRange = useMemo(
    () => getPreviousDateRange(timeRange, customStartDate, customEndDate),
    [timeRange, customStartDate, customEndDate]
  );
  const bucketSize = getBucketSize(timeRange);
  const queryParams = { include_synthetic: includeSynthetic, ...dateRange };
  const prevQueryParams = { include_synthetic: includeSynthetic, ...prevDateRange };

  // --- Data Fetching ---

  // Current period overview
  const { data: realOverview, isLoading: realOverviewLoading } = useQuery({
    queryKey: ['costs', 'overview', timeRange, includeSynthetic],
    queryFn: () => usageApi.getOverview(queryParams),
    enabled: !isDemo,
  });

  // Previous period overview (for comparison)
  const { data: realPrevOverview, isLoading: realPrevOverviewLoading } = useQuery({
    queryKey: ['costs', 'overview', 'prev', timeRange, includeSynthetic],
    queryFn: () => usageApi.getOverview(prevQueryParams),
    enabled: !isDemo,
  });

  // Timeseries
  const { data: realTimeseriesData, isLoading: realTimeseriesLoading } = useQuery({
    queryKey: ['costs', 'timeseries', timeRange, bucketSize, includeSynthetic],
    queryFn: () => usageApi.getTimeseries({ bucket_size: bucketSize, ...queryParams }),
    enabled: !isDemo,
  });

  // By Model
  const { data: realByModelData } = useQuery({
    queryKey: ['costs', 'by-model', timeRange, includeSynthetic],
    queryFn: () => usageApi.getByModel(queryParams),
    enabled: !isDemo,
  });

  // By Route
  const { data: realByRouteData } = useQuery({
    queryKey: ['costs', 'by-route', timeRange, includeSynthetic],
    queryFn: () => usageApi.getByRoute(queryParams),
    enabled: !isDemo,
  });

  // By API Key
  const { data: realByApiKeyData } = useQuery({
    queryKey: ['costs', 'by-api-key', timeRange, includeSynthetic],
    queryFn: () => usageApi.getByApiKey(queryParams),
    enabled: !isDemo,
  });

  // Routes and API Keys for name lookup
  const { data: routesData } = useQuery({
    queryKey: ['routes'],
    queryFn: () => routesApi.list(),
    enabled: !isDemo,
  });

  const { data: apiKeysData } = useQuery({
    queryKey: ['apiKeys'],
    queryFn: () => apiKeysApi.list(),
    enabled: !isDemo,
  });

  // --- Derived Data (Demo vs Real) ---

  // Use demo data when in demo mode
  const overview = isDemo ? demoData?.overview : realOverview;
  const prevOverview = isDemo
    ? { ...demoData?.overview, total_cost: (demoData?.overview?.total_cost ?? 0) * 0.85 } // Simulate previous period
    : realPrevOverview;
  const overviewLoading = isDemo ? false : realOverviewLoading;
  const prevOverviewLoading = isDemo ? false : realPrevOverviewLoading;
  const timeseriesLoading = isDemo ? false : realTimeseriesLoading;

  const timeseries = isDemo
    ? (demoData?.timeseries ?? []).map(ts => ({
        time_bucket: ts.time_bucket || ts.bucket,
        total_cost: ts.total_cost ?? ts.total_cost_micro_cents ?? 0,
        request_count: ts.request_count,
        input_tokens: ts.input_tokens,
        output_tokens: ts.output_tokens,
      }))
    : (realTimeseriesData?.data ?? []);

  const byModel = isDemo
    ? (demoData?.byModel ?? []).map(m => ({
        model: m.model,
        request_count: m.request_count,
        total_tokens: m.total_tokens ?? (m.input_tokens + m.output_tokens),
        total_cost: m.total_cost ?? 0,
        input_tokens: m.input_tokens,
        output_tokens: m.output_tokens,
        // Enhanced fields for dimension analysis
        change_pct: m.change_pct,
        trend: m.trend,
        prev_trend: m.prev_trend,
        is_anomaly: m.is_anomaly,
      }))
    : (realByModelData?.items ?? []).map(m => ({
        model: m.model,
        request_count: m.request_count,
        total_tokens: m.total_tokens,
        total_cost: m.total_cost ?? 0,
        input_tokens: m.input_tokens,
        output_tokens: m.output_tokens,
        change_pct: undefined as number | undefined,
        trend: undefined as number[] | undefined,
        prev_trend: undefined as number[] | undefined,
        is_anomaly: undefined as boolean | undefined,
      }))
    .sort((a, b) => (b.total_cost ?? 0) - (a.total_cost ?? 0));

  const byRoute = isDemo
    ? (demoData?.byRoute ?? []).map(r => ({
        route_id: r.route_id,
        route_name: r.route_name,
        request_count: r.request_count,
        total_tokens: r.total_tokens,
        total_cost_micro_cents: r.total_cost_micro_cents ?? 0,
        input_tokens: r.input_tokens,
        output_tokens: r.output_tokens,
        // Enhanced fields for dimension analysis
        change_pct: r.change_pct,
        trend: r.trend,
        prev_trend: r.prev_trend,
        is_anomaly: r.is_anomaly,
        model_breakdown: r.model_breakdown,
      }))
    : (realByRouteData?.items ?? []).map(r => ({
        route_id: r.route_id,
        route_name: '',
        request_count: r.request_count,
        total_tokens: r.total_tokens,
        total_cost_micro_cents: r.total_cost ?? 0,
        input_tokens: r.input_tokens,
        output_tokens: r.output_tokens,
        change_pct: undefined as number | undefined,
        trend: undefined as number[] | undefined,
        prev_trend: undefined as number[] | undefined,
        is_anomaly: undefined as boolean | undefined,
        model_breakdown: undefined as { model: string; share: number; cost: number; requests: number }[] | undefined,
      }))
    .sort((a, b) => (b.total_cost_micro_cents ?? 0) - (a.total_cost_micro_cents ?? 0));

  const byApiKey = isDemo
    ? (demoData?.byApiKey ?? []).map(k => ({
        api_key_id: k.api_key_id,
        api_key_name: k.api_key_name,
        request_count: k.request_count,
        total_tokens: (k.input_tokens ?? 0) + (k.output_tokens ?? 0),
        total_cost: k.total_cost ?? 0,
        input_tokens: k.input_tokens ?? 0,
        output_tokens: k.output_tokens ?? 0,
        // Enhanced fields for dimension analysis
        change_pct: k.change_pct,
        trend: k.trend,
        prev_trend: k.prev_trend,
        is_anomaly: k.is_anomaly,
        route_breakdown: k.route_breakdown,
      }))
    : (realByApiKeyData?.items ?? []).map(k => ({
        api_key_id: k.api_key_id,
        api_key_name: '',
        request_count: k.request_count,
        total_tokens: k.total_tokens,
        total_cost: k.total_cost ?? 0,
        input_tokens: k.input_tokens,
        output_tokens: k.output_tokens,
        change_pct: undefined as number | undefined,
        trend: undefined as number[] | undefined,
        prev_trend: undefined as number[] | undefined,
        is_anomaly: undefined as boolean | undefined,
        route_breakdown: undefined as { route_id: string; route_name: string; share: number; cost: number; requests: number }[] | undefined,
      }))
    .sort((a, b) => (b.total_cost ?? 0) - (a.total_cost ?? 0));

  const routes = routesData?.data ?? [];
  const apiKeys = apiKeysData?.data ?? [];

  // Lookup maps (enhanced for demo mode)
  const routeNameMap = useMemo(() => {
    const map: Record<string, string> = {};
    if (isDemo && demoData?.byRoute) {
      demoData.byRoute.forEach(r => { map[r.route_id] = r.route_name; });
    }
    routes.forEach(r => { map[r.id] = r.name; });
    return map;
  }, [routes, isDemo, demoData]);

  const apiKeyNameMap = useMemo(() => {
    const map: Record<string, string> = {};
    if (isDemo && demoData?.byApiKey) {
      demoData.byApiKey.forEach(k => { map[k.api_key_id] = k.api_key_name; });
    }
    apiKeys.forEach(k => { map[k.id] = k.name || k.key_prefix; });
    return map;
  }, [apiKeys, isDemo, demoData]);

  // Available filter options
  const filterOptions = useMemo(() => ({
    routes: byRoute.map(r => ({
      id: r.route_id,
      name: routeNameMap[r.route_id] || r.route_name || r.route_id,
    })),
    providers: (isDemo && demoData?.providers)
      ? demoData.providers.map(p => ({ id: p.id, name: p.name }))
      : [...new Set(byModel.map(m => inferProviderFromModel(m.model)))].map(p => ({ id: p, name: p })),
    apiKeys: byApiKey.map(k => ({
      id: k.api_key_id,
      name: apiKeyNameMap[k.api_key_id] || k.api_key_name || k.api_key_id.slice(0, 8) + '...',
    })),
    models: byModel.map(m => ({ id: m.model, name: m.model })),
  }), [byRoute, byModel, byApiKey, routeNameMap, apiKeyNameMap, isDemo, demoData]);

  // Cross-filtering logic - calculate filtered metrics
  const filteredMetrics = useMemo(() => {
    if (selectedFilters.length === 0) {
      // No filters applied, return original metrics
      return null;
    }

    // Get filter IDs by dimension
    const routeFilters = selectedFilters.filter(f => f.dimension === 'route').map(f => f.id);
    const providerFilters = selectedFilters.filter(f => f.dimension === 'provider').map(f => f.id);
    const apiKeyFilters = selectedFilters.filter(f => f.dimension === 'api_key').map(f => f.id);
    const modelFilters = selectedFilters.filter(f => f.dimension === 'model').map(f => f.id);

    // Filter by Route
    let filteredByRoute = byRoute;
    if (routeFilters.length > 0) {
      filteredByRoute = byRoute.filter(r => routeFilters.includes(r.route_id));
    }

    // Filter by Model
    let filteredByModel = byModel;
    if (modelFilters.length > 0) {
      filteredByModel = byModel.filter(m => modelFilters.includes(m.model));
    }

    // Filter by API Key
    let filteredByApiKey = byApiKey;
    if (apiKeyFilters.length > 0) {
      filteredByApiKey = byApiKey.filter(k => apiKeyFilters.includes(k.api_key_id));
    }

    // Filter by Provider (infer from model)
    if (providerFilters.length > 0) {
      filteredByModel = filteredByModel.filter(m => {
        const provider = inferProviderFromModel(m.model);
        return providerFilters.includes(provider) ||
               (isDemo && demoData?.providers?.some(p => providerFilters.includes(p.id) && p.model_breakdown?.some(mb => mb.model === m.model)));
      });
    }

    // Calculate aggregated metrics from filtered data
    // For cross-filtering, we need to calculate intersection metrics
    // Strategy: Use the most specific filter dimension to calculate costs

    let filteredCost = 0;
    let filteredRequests = 0;
    let filteredInputTokens = 0;
    let filteredOutputTokens = 0;

    // If route filters exist, use route data as base
    if (routeFilters.length > 0) {
      filteredByRoute.forEach(r => {
        // Apply additional model/provider filter on route's model breakdown
        if (modelFilters.length > 0 && r.model_breakdown) {
          const matchedModels = r.model_breakdown.filter(mb => modelFilters.includes(mb.model));
          matchedModels.forEach(mb => {
            filteredCost += mb.cost;
            filteredRequests += mb.requests;
          });
        } else if (providerFilters.length > 0 && r.model_breakdown) {
          const matchedModels = r.model_breakdown.filter(mb => {
            const provider = inferProviderFromModel(mb.model);
            return providerFilters.includes(provider);
          });
          matchedModels.forEach(mb => {
            filteredCost += mb.cost;
            filteredRequests += mb.requests;
          });
        } else {
          filteredCost += microCentsToDollars(r.total_cost_micro_cents);
          filteredRequests += r.request_count;
          filteredInputTokens += r.input_tokens;
          filteredOutputTokens += r.output_tokens;
        }
      });
    } else if (apiKeyFilters.length > 0) {
      // Use API key data
      filteredByApiKey.forEach(k => {
        if (routeFilters.length > 0 && k.route_breakdown) {
          const matchedRoutes = k.route_breakdown.filter(rb => routeFilters.includes(rb.route_id));
          matchedRoutes.forEach(rb => {
            filteredCost += rb.cost;
            filteredRequests += rb.requests;
          });
        } else {
          filteredCost += microCentsToDollars(k.total_cost);
          filteredRequests += k.request_count;
          filteredInputTokens += k.input_tokens;
          filteredOutputTokens += k.output_tokens;
        }
      });
    } else if (modelFilters.length > 0 || providerFilters.length > 0) {
      // Use model data
      filteredByModel.forEach(m => {
        filteredCost += microCentsToDollars(m.total_cost);
        filteredRequests += m.request_count;
        filteredInputTokens += m.input_tokens;
        filteredOutputTokens += m.output_tokens;
      });
    }

    const filteredTokens = filteredInputTokens + filteredOutputTokens;

    return {
      cost: filteredCost,
      requests: filteredRequests,
      inputTokens: filteredInputTokens,
      outputTokens: filteredOutputTokens,
      totalTokens: filteredTokens,
      costPerRequest: filteredRequests > 0 ? filteredCost / filteredRequests : 0,
      costPer1kTokens: filteredTokens > 0 ? (filteredCost / filteredTokens) * 1000 : 0,
      inputCostRatio: filteredTokens > 0 ? (filteredInputTokens / filteredTokens) * 100 : 0,
      outputCostRatio: filteredTokens > 0 ? (filteredOutputTokens / filteredTokens) * 100 : 0,
    };
  }, [selectedFilters, byRoute, byModel, byApiKey, isDemo, demoData]);

  // Use filtered or original metrics
  const displayCost = filteredMetrics?.cost ?? microCentsToDollars(
    overview?.total_cost ?? (overview as { total_cost_micro_cents?: number })?.total_cost_micro_cents ?? 0
  );
  const displayRequests = filteredMetrics?.requests ?? (overview?.total_requests ?? 0);
  const displayInputTokens = filteredMetrics?.inputTokens ?? (overview?.total_input_tokens ?? 0);
  const displayOutputTokens = filteredMetrics?.outputTokens ?? (overview?.total_output_tokens ?? 0);
  const displayTotalTokens = filteredMetrics?.totalTokens ?? (overview?.total_tokens ?? 0);
  const displayCostPerRequest = filteredMetrics?.costPerRequest ?? (displayRequests > 0 ? displayCost / displayRequests : 0);
  const displayCostPer1kTokens = filteredMetrics?.costPer1kTokens ?? (displayTotalTokens > 0 ? (displayCost / displayTotalTokens) * 1000 : 0);
  const displayInputCostRatio = filteredMetrics?.inputCostRatio ?? (displayTotalTokens > 0 ? (displayInputTokens / displayTotalTokens) * 100 : 0);
  const displayOutputCostRatio = filteredMetrics?.outputCostRatio ?? (displayTotalTokens > 0 ? (displayOutputTokens / displayTotalTokens) * 100 : 0);

  // Calculate related breakdowns for cross-filter results panel
  const relatedBreakdowns = useMemo((): RelatedBreakdown[] => {
    if (selectedFilters.length === 0 || !filteredMetrics) return [];

    const selectedDimensions = new Set(selectedFilters.map(f => f.dimension));
    const breakdowns: RelatedBreakdown[] = [];
    const filteredCost = filteredMetrics.cost;

    // Get filter IDs
    const routeFilters = selectedFilters.filter(f => f.dimension === 'route').map(f => f.id);
    const providerFilters = selectedFilters.filter(f => f.dimension === 'provider').map(f => f.id);
    const apiKeyFilters = selectedFilters.filter(f => f.dimension === 'api_key').map(f => f.id);
    const modelFilters = selectedFilters.filter(f => f.dimension === 'model').map(f => f.id);

    // If Route is selected, show Model breakdown from that Route
    if (routeFilters.length > 0 && !selectedDimensions.has('model')) {
      const modelMap: Record<string, { cost: number; requests: number }> = {};
      byRoute
        .filter(r => routeFilters.includes(r.route_id))
        .forEach(r => {
          if (r.model_breakdown) {
            r.model_breakdown.forEach(mb => {
              if (!modelMap[mb.model]) {
                modelMap[mb.model] = { cost: 0, requests: 0 };
              }
              modelMap[mb.model].cost += mb.cost;
              modelMap[mb.model].requests += mb.requests;
            });
          }
        });
      const items = Object.entries(modelMap)
        .map(([model, data]) => ({
          id: model,
          name: model,
          cost: data.cost,
          requests: data.requests,
          share: filteredCost > 0 ? (data.cost / filteredCost) * 100 : 0,
        }))
        .sort((a, b) => b.cost - a.cost);
      if (items.length > 0) {
        breakdowns.push({ dimension: 'model', items });
      }
    }

    // If API Key is selected, show Route breakdown from that API Key
    if (apiKeyFilters.length > 0 && !selectedDimensions.has('route')) {
      const routeMap: Record<string, { name: string; cost: number; requests: number }> = {};
      byApiKey
        .filter(k => apiKeyFilters.includes(k.api_key_id))
        .forEach(k => {
          if (k.route_breakdown) {
            k.route_breakdown.forEach(rb => {
              if (!routeMap[rb.route_id]) {
                routeMap[rb.route_id] = { name: rb.route_name, cost: 0, requests: 0 };
              }
              routeMap[rb.route_id].cost += rb.cost;
              routeMap[rb.route_id].requests += rb.requests;
            });
          }
        });
      const items = Object.entries(routeMap)
        .map(([id, data]) => ({
          id,
          name: data.name || id,
          cost: data.cost,
          requests: data.requests,
          share: filteredCost > 0 ? (data.cost / filteredCost) * 100 : 0,
        }))
        .sort((a, b) => b.cost - a.cost);
      if (items.length > 0) {
        breakdowns.push({ dimension: 'route', items });
      }
    }

    // If Model is selected, show Provider breakdown
    if (modelFilters.length > 0 && !selectedDimensions.has('provider')) {
      const providerMap: Record<string, { cost: number; requests: number }> = {};
      byModel
        .filter(m => modelFilters.includes(m.model))
        .forEach(m => {
          const provider = inferProviderFromModel(m.model);
          if (!providerMap[provider]) {
            providerMap[provider] = { cost: 0, requests: 0 };
          }
          providerMap[provider].cost += microCentsToDollars(m.total_cost);
          providerMap[provider].requests += m.request_count;
        });
      const items = Object.entries(providerMap)
        .map(([provider, data]) => ({
          id: provider,
          name: provider,
          cost: data.cost,
          requests: data.requests,
          share: filteredCost > 0 ? (data.cost / filteredCost) * 100 : 0,
        }))
        .sort((a, b) => b.cost - a.cost);
      if (items.length > 0) {
        breakdowns.push({ dimension: 'provider', items });
      }
    }

    // If Provider is selected, show Model breakdown from that Provider
    if (providerFilters.length > 0 && !selectedDimensions.has('model')) {
      const modelMap: Record<string, { cost: number; requests: number }> = {};

      // Use demo provider data if available
      if (isDemo && demoData?.providers) {
        demoData.providers
          .filter(p => providerFilters.includes(p.id) || providerFilters.includes(p.name))
          .forEach(p => {
            if (p.model_breakdown) {
              p.model_breakdown.forEach(mb => {
                if (!modelMap[mb.model]) {
                  modelMap[mb.model] = { cost: 0, requests: 0 };
                }
                modelMap[mb.model].cost += mb.cost;
                modelMap[mb.model].requests += mb.requests;
              });
            }
          });
      } else {
        // Fallback: infer from model data
        byModel
          .filter(m => {
            const provider = inferProviderFromModel(m.model);
            return providerFilters.includes(provider);
          })
          .forEach(m => {
            if (!modelMap[m.model]) {
              modelMap[m.model] = { cost: 0, requests: 0 };
            }
            modelMap[m.model].cost += microCentsToDollars(m.total_cost);
            modelMap[m.model].requests += m.request_count;
          });
      }

      const items = Object.entries(modelMap)
        .map(([model, data]) => ({
          id: model,
          name: model,
          cost: data.cost,
          requests: data.requests,
          share: filteredCost > 0 ? (data.cost / filteredCost) * 100 : 0,
        }))
        .sort((a, b) => b.cost - a.cost);
      if (items.length > 0) {
        breakdowns.push({ dimension: 'model', items });
      }
    }

    // Show API Key breakdown if we have route or model filters (and api_key not selected)
    if ((routeFilters.length > 0 || modelFilters.length > 0) && !selectedDimensions.has('api_key')) {
      // This would require more complex cross-referencing which we don't have
      // For now, we show all API keys proportionally
      const apiKeyItems = byApiKey.map(k => ({
        id: k.api_key_id,
        name: apiKeyNameMap[k.api_key_id] || k.api_key_name || k.api_key_id.slice(0, 8) + '...',
        cost: microCentsToDollars(k.total_cost),
        requests: k.request_count,
        share: 0, // Will be calculated below
      }));

      const apiKeyTotal = apiKeyItems.reduce((sum, k) => sum + k.cost, 0);
      apiKeyItems.forEach(k => {
        k.share = apiKeyTotal > 0 ? (k.cost / apiKeyTotal) * 100 : 0;
      });

      // Only add if we don't already have too many breakdowns
      if (breakdowns.length < 2 && apiKeyItems.length > 0) {
        breakdowns.push({
          dimension: 'api_key',
          items: apiKeyItems.sort((a, b) => b.cost - a.cost),
        });
      }
    }

    return breakdowns.slice(0, 2); // Maximum 2 related breakdowns
  }, [selectedFilters, filteredMetrics, byRoute, byModel, byApiKey, apiKeyNameMap, isDemo, demoData]);

  // Overview metrics (original - for comparison)
  const totalCost = microCentsToDollars(
    overview?.total_cost ?? (overview as { total_cost_micro_cents?: number })?.total_cost_micro_cents ?? 0
  );
  const prevTotalCost = microCentsToDollars(
    prevOverview?.total_cost ?? (prevOverview as { total_cost_micro_cents?: number })?.total_cost_micro_cents ?? 0
  );
  const totalTokens = overview?.total_tokens ?? 0;
  const inputTokens = overview?.total_input_tokens ?? 0;
  const outputTokens = overview?.total_output_tokens ?? 0;
  const totalRequests = overview?.total_requests ?? 0;

  // Unit economics (original values - used in dynamic suggestions)
  const costPerRequest = totalRequests > 0 ? totalCost / totalRequests : 0;
  const costPer1kTokens = totalTokens > 0 ? (totalCost / totalTokens) * 1000 : 0;
  const inputCostRatio = totalTokens > 0 ? (inputTokens / totalTokens) * 100 : 0;
  const outputCostRatio = totalTokens > 0 ? (outputTokens / totalTokens) * 100 : 0;
  void costPerRequest; void costPer1kTokens; void inputCostRatio; // Suppress warnings for conditionally used values

  // Group by Provider (use demo data if available, otherwise infer from model)
  const byProvider = useMemo(() => {
    if (isDemo && demoData?.providers) {
      // Use demo data with enhanced fields
      return demoData.providers.map(p => ({
        provider: p.name,
        provider_id: p.id,
        cost: microCentsToDollars(p.total_cost ?? 0),
        requests: p.request_count,
        tokens: 0, // Not tracked in providers
        change_pct: p.change_pct,
        trend: p.trend,
        prev_trend: p.prev_trend,
        is_anomaly: p.is_anomaly,
        model_breakdown: p.model_breakdown,
      })).sort((a, b) => b.cost - a.cost);
    }
    // Fallback: infer from model data
    const providerMap: Record<string, { cost: number; requests: number; tokens: number }> = {};
    byModel.forEach(m => {
      const provider = inferProviderFromModel(m.model);
      if (!providerMap[provider]) {
        providerMap[provider] = { cost: 0, requests: 0, tokens: 0 };
      }
      providerMap[provider].cost += microCentsToDollars(m.total_cost);
      providerMap[provider].requests += m.request_count;
      providerMap[provider].tokens += m.total_tokens;
    });
    return Object.entries(providerMap)
      .map(([provider, data]) => ({
        provider,
        provider_id: '',
        ...data,
        change_pct: undefined as number | undefined,
        trend: undefined as number[] | undefined,
        prev_trend: undefined as number[] | undefined,
        is_anomaly: undefined as boolean | undefined,
        model_breakdown: undefined as { model: string; share: number; cost: number; requests: number }[] | undefined,
      }))
      .sort((a, b) => b.cost - a.cost);
  }, [byModel, isDemo, demoData]);

  // Calculate filter ratio for scaling charts
  const filterRatio = useMemo(() => {
    if (selectedFilters.length === 0 || !filteredMetrics) return 1;
    return totalCost > 0 ? filteredMetrics.cost / totalCost : 1;
  }, [selectedFilters.length, filteredMetrics, totalCost]);

  // Cost trend data - scaled by filter ratio when filters applied
  const costTrendData = useMemo(() => {
    return timeseries.map(ts => ({
      time_bucket: ts.time_bucket,
      cost: microCentsToDollars(ts.total_cost ?? 0) * filterRatio,
    }));
  }, [timeseries, filterRatio]);

  // Cumulative cost - scaled by filter ratio when filters applied
  const cumulativeCostData = useMemo(() => {
    let cumulative = 0;
    return timeseries.map(ts => {
      cumulative += microCentsToDollars(ts.total_cost ?? 0) * filterRatio;
      return { time_bucket: ts.time_bucket, cumulative };
    });
  }, [timeseries, filterRatio]);

  // Predict monthly cost (linear extrapolation)
  const predictedMonthlyCost = useMemo(() => {
    if (timeseries.length < 2) return 0;
    const daysInRange = (new Date(dateRange.end_date).getTime() - new Date(dateRange.start_date).getTime()) / (1000 * 60 * 60 * 24);
    if (daysInRange <= 0) return 0;
    const dailyAvg = totalCost / daysInRange;
    return dailyAvg * 30;
  }, [timeseries, totalCost, dateRange]);

  // Top models by cost
  const topModels = useMemo(() => {
    return byModel
      .map(m => ({
        name: m.model,
        cost: microCentsToDollars(m.total_cost),
        percentage: totalCost > 0 ? (microCentsToDollars(m.total_cost) / totalCost) * 100 : 0,
      }))
      .sort((a, b) => b.cost - a.cost)
      .slice(0, 5);
  }, [byModel, totalCost]);

  // All models for list
  const allModels = useMemo(() => {
    return byModel
      .map(m => ({
        name: m.model,
        cost: microCentsToDollars(m.total_cost),
        percentage: totalCost > 0 ? (microCentsToDollars(m.total_cost) / totalCost) * 100 : 0,
      }))
      .sort((a, b) => b.cost - a.cost);
  }, [byModel, totalCost]);

  // All routes for list
  const allRoutes = useMemo(() => {
    return byRoute
      .map(r => ({
        id: r.route_id,
        name: routeNameMap[r.route_id] || r.route_id,
        cost: microCentsToDollars(r.total_cost_micro_cents),
        percentage: totalCost > 0 ? (microCentsToDollars(r.total_cost_micro_cents) / totalCost) * 100 : 0,
      }))
      .sort((a, b) => b.cost - a.cost);
  }, [byRoute, totalCost, routeNameMap]);

  // All API keys for list
  const allApiKeys = useMemo(() => {
    return byApiKey
      .map(k => ({
        id: k.api_key_id,
        name: apiKeyNameMap[k.api_key_id] || k.api_key_id.slice(0, 8) + '...',
        cost: microCentsToDollars(k.total_cost),
        percentage: totalCost > 0 ? (microCentsToDollars(k.total_cost) / totalCost) * 100 : 0,
      }))
      .sort((a, b) => b.cost - a.cost);
  }, [byApiKey, totalCost, apiKeyNameMap]);

  // Cache, budget, heatmap, attribution data
  const cacheStats = isDemo ? demoData?.cacheStats : null;
  const budget = isDemo ? demoData?.budget : null;
  const hourlyHeatmap = isDemo ? demoData?.hourlyHeatmap : null;
  const costAnomalies = isDemo ? demoData?.costAnomalies : null;

  // Dynamic optimization suggestions (generated from actual data)
  const dynamicSuggestions = useMemo(() => {
    const suggestions: { priority: 'high' | 'medium' | 'low'; title: string; description: string; impact: string; color: string }[] = [];

    // 1. Check if single model cost ratio is too high
    if (topModels.length > 0 && topModels[0].percentage > 40) {
      suggestions.push({
        priority: 'high',
        title: t('costs.suggestions.highCostRatioTitle', { name: topModels[0].name }),
        description: t('costs.suggestions.highCostRatioDesc', { percentage: topModels[0].percentage.toFixed(1) }),
        impact: t('costs.suggestions.potentialSavings', { amount: formatDollars(topModels[0].cost * 0.3) }),
        color: 'rose',
      });
    }

    // 2. Check if output tokens are too high (may need prompt optimization)
    if (outputCostRatio > 35) {
      suggestions.push({
        priority: 'medium',
        title: t('costs.suggestions.highOutputTokenRatio'),
        description: t('costs.suggestions.highOutputTokenRatioDesc', { percentage: outputCostRatio.toFixed(1) }),
        impact: t('costs.suggestions.estimatedSavings10_20'),
        color: 'amber',
      });
    }

    // 3. Cache suggestion (if hit rate below 20%)
    if (cacheStats && cacheStats.hit_rate < 20) {
      suggestions.push({
        priority: 'medium',
        title: t('costs.suggestions.lowCacheHitRate'),
        description: t('costs.suggestions.lowCacheHitRateDesc', { rate: cacheStats.hit_rate.toFixed(1) }),
        impact: t('costs.suggestions.estimatedMonthlySavings', { amount: formatDollars(totalCost * 0.15) }),
        color: 'blue',
      });
    } else if (!cacheStats || !cacheStats.enabled) {
      suggestions.push({
        priority: 'medium',
        title: t('costs.suggestions.enableSemanticCache'),
        description: t('costs.suggestions.enableSemanticCacheDesc'),
        impact: t('costs.suggestions.estimatedSavings15_25'),
        color: 'blue',
      });
    }

    // 4. Check for underused expensive models
    const expensiveModels = allModels.filter(m =>
      m.name.includes('gpt-4') && !m.name.includes('mini') && m.percentage < 10
    );
    if (expensiveModels.length > 0) {
      suggestions.push({
        priority: 'low',
        title: t('costs.suggestions.considerModelDowngrade'),
        description: t('costs.suggestions.considerModelDowngradeDesc', { name: expensiveModels[0].name }),
        impact: t('costs.suggestions.perRequestCostReduction90'),
        color: 'slate',
      });
    }

    // 5. Check if cost is concentrated in single route
    if (allRoutes.length > 0 && allRoutes[0].percentage > 45) {
      suggestions.push({
        priority: 'low',
        title: t('costs.suggestions.costConcentratedInSingleRoute'),
        description: t('costs.suggestions.costConcentratedInSingleRouteDesc', { name: allRoutes[0].name, percentage: allRoutes[0].percentage.toFixed(1) }),
        impact: t('costs.suggestions.targetedOptimization'),
        color: 'indigo',
      });
    }

    return suggestions.sort((a, b) => {
      const priorityOrder = { high: 0, medium: 1, low: 2 };
      return priorityOrder[a.priority] - priorityOrder[b.priority];
    });
  }, [topModels, outputCostRatio, cacheStats, totalCost, allModels, allRoutes]);

  const loading = overviewLoading;
  const chartLoading = timeseriesLoading;

  return (
    <div className="space-y-6 animate-in fade-in duration-300">

      {/* ===== Overview ===== */}
      <CollapsibleSection title={t('costs.overview')} icon={DollarSign} defaultOpen={true}>
        {/* Cross filter */}
        <CrossFilter
          selectedFilters={selectedFilters}
          onAddFilter={addFilter}
          onRemoveFilter={removeFilter}
          onClearAll={clearAllFilters}
          availableOptions={filterOptions}
        />

        {/* Cross filter results panel - correlated analysis */}
        <CrossFilterResults
          selectedFilters={selectedFilters}
          filteredCost={displayCost}
          totalCost={totalCost}
          relatedBreakdowns={relatedBreakdowns}
          formatDollars={formatDollars}
        />

        {/* Summary cards */}
        <div className="grid grid-cols-2 md:grid-cols-3 lg:grid-cols-6 gap-4 mb-6">
          <MetricCard
            title={selectedFilters.length > 0 ? t('costs.filteredCost') : t('costs.totalCost')}
            value={formatDollars(displayCost)}
            subtitle={selectedFilters.length > 0 ? t('costs.nFiltersApplied', { count: selectedFilters.length }) : t('costs.timePeriod', { range: timeRange })}
            icon={DollarSign}
            trend={displayCost > prevTotalCost ? 'up' : displayCost < prevTotalCost ? 'down' : 'neutral'}
            trendValue={prevTotalCost > 0 && selectedFilters.length === 0 ? `${((displayCost - prevTotalCost) / prevTotalCost * 100).toFixed(1)}%` : undefined}
            loading={loading}
          />
          <MetricCard
            title={t('costs.costPerRequest')}
            value={formatDollars(displayCostPerRequest)}
            subtitle={t('costs.avgPerRequestCost')}
            icon={Target}
            loading={loading}
          />
          <MetricCard
            title={t('costs.costPerKToken')}
            value={formatDollars(displayCostPer1kTokens)}
            subtitle={t('costs.actualUnitPrice')}
            icon={TrendingUp}
            loading={loading}
          />
          <MetricCard
            title={t('metrics.inputTokens')}
            value={formatCompactNumber(displayInputTokens)}
            subtitle={`${t('costs.share')} ${formatPercent(displayInputCostRatio)}`}
            icon={Zap}
            loading={loading}
          />
          <MetricCard
            title={t('metrics.outputTokens')}
            value={formatCompactNumber(displayOutputTokens)}
            subtitle={`${t('costs.share')} ${formatPercent(displayOutputCostRatio)}`}
            icon={Zap}
            loading={loading}
          />
          <MetricCard
            title={t('costs.monthlyForecast')}
            value={formatDollars(selectedFilters.length > 0 ? displayCost * 30 / 7 : predictedMonthlyCost)}
            subtitle={t('costs.atCurrentRate')}
            icon={Calendar}
            variant={predictedMonthlyCost > totalCost * 10 ? 'warning' : 'default'}
            loading={chartLoading}
          />
        </div>

        {/* Cost trend charts */}
        <div className="grid grid-cols-1 lg:grid-cols-2 gap-6">
          <ChartCard title={t('costs.trend')} subtitle={t('costs.costPerPeriod')} loading={chartLoading}>
            <ResponsiveContainer width="100%" height="100%">
              <LineChart data={costTrendData} margin={{ top: 10, right: 10, left: 0, bottom: 0 }}>
                <CartesianGrid strokeDasharray="3 3" stroke="#f1f5f9" vertical={false} />
                <XAxis dataKey="time_bucket" tickFormatter={(v) => formatXAxisTime(v, timeRange)} tick={{ fontSize: 10, fill: '#94a3b8' }} axisLine={{ stroke: '#e2e8f0' }} tickLine={false} />
                <YAxis tickFormatter={(v) => formatDollars(v)} tick={{ fontSize: 10, fill: '#94a3b8' }} axisLine={false} tickLine={false} width={60} />
                <RechartsTooltip contentStyle={tooltipStyle} labelFormatter={(label) => new Date(label).toLocaleString(getDateLocale(), { timeZone: getTimezone() })} formatter={(value: number) => [formatDollars(value), t('metrics.cost')]} />
                <Line type="monotone" dataKey="cost" stroke={COLORS.primary} strokeWidth={2} dot={false} />
              </LineChart>
            </ResponsiveContainer>
          </ChartCard>

          <ChartCard title={t('costs.cumulativeCost')} subtitle={t('costs.periodCumulative', { range: timeRange })} loading={chartLoading}>
            <ResponsiveContainer width="100%" height="100%">
              <LineChart data={cumulativeCostData} margin={{ top: 10, right: 10, left: 0, bottom: 0 }}>
                <CartesianGrid strokeDasharray="3 3" stroke="#f1f5f9" vertical={false} />
                <XAxis dataKey="time_bucket" tickFormatter={(v) => formatXAxisTime(v, timeRange)} tick={{ fontSize: 10, fill: '#94a3b8' }} axisLine={{ stroke: '#e2e8f0' }} tickLine={false} />
                <YAxis tickFormatter={(v) => formatDollars(v)} tick={{ fontSize: 10, fill: '#94a3b8' }} axisLine={false} tickLine={false} width={60} />
                <RechartsTooltip contentStyle={tooltipStyle} labelFormatter={(label) => new Date(label).toLocaleString(getDateLocale(), { timeZone: getTimezone() })} formatter={(value: number) => [formatDollars(value), t('costs.cumulativeCost')]} />
                <Line type="monotone" dataKey="cumulative" stroke={COLORS.success} strokeWidth={2} dot={false} />
              </LineChart>
            </ResponsiveContainer>
          </ChartCard>
        </div>
      </CollapsibleSection>

      {/* ===== Dimension Analysis ===== */}
      <CollapsibleSection title={t('costs.dimensionAnalysis')} icon={Server} defaultOpen={true} badge={t('costs.nDimensions', { count: 4 })}>
        {/* Legend */}
        <div className="flex flex-wrap items-center gap-4 mb-4 text-xs text-slate-500">
          <div className="flex items-center gap-1">
            <div className="w-10 h-3 bg-slate-100 rounded overflow-hidden">
              <div className="w-3/4 h-full bg-indigo-500" />
            </div>
            <span>{t('costs.costShare')}</span>
          </div>
          <div className="flex items-center gap-1">
            <Sparkline data={[1, 2, 1.5, 3, 2.5, 4, 3.5]} color="#6366F1" height={12} />
            <span>{t('costs.sevenDayTrend')}</span>
          </div>
          <div className="flex items-center gap-1">
            <ArrowUpRight className="w-3 h-3 text-rose-500" />
            <span>{t('costs.periodUp')}</span>
          </div>
          <div className="flex items-center gap-1">
            <ArrowDownRight className="w-3 h-3 text-emerald-500" />
            <span>{t('costs.periodDown')}</span>
          </div>
          <div className="flex items-center gap-1">
            <AlertTriangle className="w-3 h-3 text-rose-500" />
            <span>{t('costs.anomaly')}</span>
          </div>
        </div>

        <div className="grid grid-cols-1 lg:grid-cols-2 gap-6">
          {/* Provider dimension - with cross analysis */}
          <div className="bg-white rounded-xl border border-slate-200 p-4">
            <div className="flex items-center justify-between mb-4">
              <div className="flex items-center gap-2">
                <Server className="w-4 h-4 text-indigo-500" />
                <h4 className="text-sm font-semibold text-slate-700">{t('costs.byProvider')}</h4>
                <span className="text-xs text-slate-400">({t('costs.clickToExpandModelDist')})</span>
              </div>
              <span className="text-xs text-slate-500">{byProvider.length} {t('costs.items')}</span>
            </div>
            <div className="max-h-[400px] overflow-y-auto">
              {byProvider.map((p, idx) => {
                const hasModelBreakdown = isDemo && p.model_breakdown && p.model_breakdown.length > 0;
                return (
                  <EnhancedItemRow
                    key={p.provider}
                    rank={idx + 1}
                    name={p.provider}
                    cost={p.cost}
                    percentage={totalCost > 0 ? (p.cost / totalCost) * 100 : 0}
                    color={PIE_COLORS[idx % PIE_COLORS.length]}
                    changePct={p.change_pct}
                    trend={p.trend}
                    isAnomaly={p.is_anomaly}
                    isExpanded={expandedProviders.has(p.provider_id || p.provider)}
                    onToggle={hasModelBreakdown ? () => toggleProviderExpand(p.provider_id || p.provider) : undefined}
                    onTrendClick={p.trend ? () => openTrendModal(p.provider, p.trend!, PIE_COLORS[idx % PIE_COLORS.length], p.change_pct, p.prev_trend) : undefined}
                  >
                    {hasModelBreakdown && (
                      <div className="space-y-1 mt-2">
                        <div className="text-xs text-slate-500 mb-2">{t('costs.modelDistribution')}:</div>
                        {p.model_breakdown!.map((mb, mIdx) => (
                          <div key={mIdx} className="flex items-center gap-2 text-xs">
                            <div className="w-28 text-slate-600 truncate">{mb.model}</div>
                            <div className="flex-1 bg-slate-200 rounded-full h-1.5">
                              <div
                                className="h-1.5 rounded-full bg-indigo-400"
                                style={{ width: `${mb.share}%` }}
                              />
                            </div>
                            <div className="w-10 text-right text-slate-500">{mb.share}%</div>
                            <div className="w-16 text-right text-slate-700 font-medium">{formatDollars(mb.cost)}</div>
                          </div>
                        ))}
                      </div>
                    )}
                  </EnhancedItemRow>
                );
              })}
              {byProvider.length === 0 && (
                <div className="text-center text-slate-500 py-8">{t('costs.noData')}</div>
              )}
            </div>
          </div>

          {/* Model dimension - with enhanced data */}
          <div className="bg-white rounded-xl border border-slate-200 p-4">
            <div className="flex items-center justify-between mb-4">
              <div className="flex items-center gap-2">
                <Cpu className="w-4 h-4 text-purple-500" />
                <h4 className="text-sm font-semibold text-slate-700">{t('costs.byModel')}</h4>
              </div>
              <span className="text-xs text-slate-500">{byModel.length} {t('costs.items')}</span>
            </div>
            <div className="max-h-[350px] overflow-y-auto">
              {byModel.map((m, idx) => (
                <EnhancedItemRow
                  key={m.model}
                  rank={idx + 1}
                  name={m.model}
                  cost={microCentsToDollars(m.total_cost)}
                  percentage={totalCost > 0 ? (microCentsToDollars(m.total_cost) / totalCost) * 100 : 0}
                  color={PIE_COLORS[idx % PIE_COLORS.length]}
                  changePct={m.change_pct}
                  trend={m.trend}
                  isAnomaly={m.is_anomaly}
                  onTrendClick={m.trend ? () => openTrendModal(m.model, m.trend!, PIE_COLORS[idx % PIE_COLORS.length], m.change_pct, m.prev_trend) : undefined}
                />
              ))}
              {byModel.length === 0 && (
                <div className="text-center text-slate-500 py-8">{t('costs.noData')}</div>
              )}
            </div>
          </div>

          {/* Route dimension - with cross analysis */}
          <div className="bg-white rounded-xl border border-slate-200 p-4">
            <div className="flex items-center justify-between mb-4">
              <div className="flex items-center gap-2">
                <Network className="w-4 h-4 text-emerald-500" />
                <h4 className="text-sm font-semibold text-slate-700">{t('costs.byRoute')}</h4>
                <span className="text-xs text-slate-400">({t('costs.clickToExpandModelDist')})</span>
              </div>
              <span className="text-xs text-slate-500">{byRoute.length} {t('costs.items')}</span>
            </div>
            <div className="max-h-[400px] overflow-y-auto">
              {byRoute.map((r, idx) => {
                const cost = microCentsToDollars(r.total_cost_micro_cents);
                const percentage = totalCost > 0 ? (cost / totalCost) * 100 : 0;
                const hasModelBreakdown = isDemo && r.model_breakdown && r.model_breakdown.length > 0;

                const routeName = routeNameMap[r.route_id] || r.route_name || r.route_id;
                return (
                  <EnhancedItemRow
                    key={r.route_id}
                    rank={idx + 1}
                    name={routeName}
                    cost={cost}
                    percentage={percentage}
                    color={PIE_COLORS[idx % PIE_COLORS.length]}
                    changePct={r.change_pct}
                    trend={r.trend}
                    isAnomaly={r.is_anomaly}
                    isExpanded={expandedRoutes.has(r.route_id)}
                    onToggle={hasModelBreakdown ? () => toggleRouteExpand(r.route_id) : undefined}
                    onTrendClick={r.trend ? () => openTrendModal(routeName, r.trend!, PIE_COLORS[idx % PIE_COLORS.length], r.change_pct, r.prev_trend) : undefined}
                  >
                    {hasModelBreakdown && (
                      <div className="space-y-1 mt-2">
                        <div className="text-xs text-slate-500 mb-2">{t('costs.modelDistribution')}:</div>
                        {r.model_breakdown!.map((mb, mIdx) => (
                          <div key={mIdx} className="flex items-center gap-2 text-xs">
                            <div className="w-24 text-slate-600 truncate">{mb.model}</div>
                            <div className="flex-1 bg-slate-200 rounded-full h-1.5">
                              <div
                                className="h-1.5 rounded-full bg-purple-400"
                                style={{ width: `${mb.share}%` }}
                              />
                            </div>
                            <div className="w-10 text-right text-slate-500">{mb.share}%</div>
                            <div className="w-16 text-right text-slate-700 font-medium">{formatDollars(mb.cost)}</div>
                          </div>
                        ))}
                      </div>
                    )}
                  </EnhancedItemRow>
                );
              })}
              {byRoute.length === 0 && (
                <div className="text-center text-slate-500 py-8">{t('costs.noData')}</div>
              )}
            </div>
          </div>

          {/* API Key dimension - with cross analysis */}
          <div className="bg-white rounded-xl border border-slate-200 p-4">
            <div className="flex items-center justify-between mb-4">
              <div className="flex items-center gap-2">
                <Key className="w-4 h-4 text-amber-500" />
                <h4 className="text-sm font-semibold text-slate-700">{t('costs.byApiKey')}</h4>
                <span className="text-xs text-slate-400">({t('costs.clickToExpandRouteDist')})</span>
              </div>
              <span className="text-xs text-slate-500">{byApiKey.length} {t('costs.items')}</span>
            </div>
            <div className="max-h-[400px] overflow-y-auto">
              {byApiKey.map((k, idx) => {
                const cost = k.total_cost ? microCentsToDollars(k.total_cost) : (allApiKeys.find(a => a.id === k.api_key_id)?.cost ?? 0);
                const percentage = totalCost > 0 ? (cost / totalCost) * 100 : 0;
                const hasRouteBreakdown = isDemo && k.route_breakdown && k.route_breakdown.length > 0;
                const keyName = apiKeyNameMap[k.api_key_id] || k.api_key_name || k.api_key_id.slice(0, 8) + '...';

                return (
                  <EnhancedItemRow
                    key={k.api_key_id}
                    rank={idx + 1}
                    name={keyName}
                    cost={cost}
                    percentage={percentage}
                    color={PIE_COLORS[idx % PIE_COLORS.length]}
                    changePct={k.change_pct}
                    trend={k.trend}
                    isAnomaly={k.is_anomaly}
                    isExpanded={expandedApiKeys.has(k.api_key_id)}
                    onToggle={hasRouteBreakdown ? () => toggleApiKeyExpand(k.api_key_id) : undefined}
                    onTrendClick={k.trend ? () => openTrendModal(keyName, k.trend!, PIE_COLORS[idx % PIE_COLORS.length], k.change_pct, k.prev_trend) : undefined}
                  >
                    {hasRouteBreakdown && (
                      <div className="space-y-1 mt-2">
                        <div className="text-xs text-slate-500 mb-2">{t('costs.routeDistribution')}:</div>
                        {k.route_breakdown!.map((rb, rIdx) => (
                          <div key={rIdx} className="flex items-center gap-2 text-xs">
                            <div className="w-24 text-slate-600 truncate">{rb.route_name}</div>
                            <div className="flex-1 bg-slate-200 rounded-full h-1.5">
                              <div
                                className="h-1.5 rounded-full bg-amber-400"
                                style={{ width: `${rb.share}%` }}
                              />
                            </div>
                            <div className="w-10 text-right text-slate-500">{rb.share}%</div>
                            <div className="w-16 text-right text-slate-700 font-medium">{formatDollars(rb.cost)}</div>
                          </div>
                        ))}
                      </div>
                    )}
                  </EnhancedItemRow>
                );
              })}
              {byApiKey.length === 0 && (
                <div className="text-center text-slate-500 py-8">{t('costs.noData')}</div>
              )}
            </div>
          </div>
        </div>
      </CollapsibleSection>

      {/* ===== Cache Savings ===== */}
      <CollapsibleSection title={t('costs.cacheSavings')} icon={Database} defaultOpen={true} badge={cacheStats ? `${cacheStats.hit_rate.toFixed(1)}%` : undefined}>
        {cacheStats ? (
          <div className="space-y-6">
            {/* Cache overview cards */}
            <div className="grid grid-cols-2 md:grid-cols-4 gap-4">
              <div className="bg-gradient-to-br from-emerald-500 to-teal-600 rounded-xl p-4 text-white">
                <div className="flex items-center gap-2 mb-2">
                  <Database className="w-4 h-4" />
                  <span className="text-xs text-emerald-100">{t('costs.cacheHitRate')}</span>
                </div>
                <div className="text-2xl font-bold">{cacheStats.hit_rate.toFixed(1)}%</div>
                <div className="text-xs text-emerald-100 mt-1">{formatCompactNumber(cacheStats.total_hits)} {t('costs.hits')}</div>
              </div>
              <div className="bg-white rounded-xl border border-slate-200 p-4">
                <div className="text-xs text-slate-500 mb-1">{t('costs.totalSavings')}</div>
                <div className="text-2xl font-bold text-emerald-600">{formatDollars(cacheStats.total_savings)}</div>
                <div className="text-xs text-slate-500 mt-1">{t('costs.ofOriginalCost', { percentage: cacheStats.savings_percentage.toFixed(1) })}</div>
              </div>
              <div className="bg-white rounded-xl border border-slate-200 p-4">
                <div className="text-xs text-slate-500 mb-1">{t('costs.semanticCacheHits')}</div>
                <div className="text-2xl font-bold text-indigo-600">{formatCompactNumber(cacheStats.semantic_hits)}</div>
                <div className="text-xs text-slate-500 mt-1">{t('costs.similarQueryReuse')}</div>
              </div>
              <div className="bg-white rounded-xl border border-slate-200 p-4">
                <div className="text-xs text-slate-500 mb-1">{t('costs.exactCacheHits')}</div>
                <div className="text-2xl font-bold text-blue-600">{formatCompactNumber(cacheStats.exact_hits)}</div>
                <div className="text-xs text-slate-500 mt-1">{t('costs.exactMatch')}</div>
              </div>
            </div>

            {/* Cache effect by model */}
            <div className="bg-white rounded-xl border border-slate-200 p-4">
              <div className="flex items-center gap-2 mb-4">
                <Cpu className="w-4 h-4 text-slate-500" />
                <h4 className="text-sm font-semibold text-slate-700">{t('costs.cacheEffectByModel')}</h4>
              </div>
              <div className="space-y-3">
                {cacheStats.by_model.map((m) => (
                  <div key={m.model} className="flex items-center gap-4">
                    <div className="w-32 text-sm text-slate-700 truncate">{m.model}</div>
                    <div className="flex-1">
                      <div className="flex items-center gap-2">
                        <div className="flex-1 bg-slate-100 rounded-full h-2">
                          <div
                            className="h-2 rounded-full bg-emerald-500"
                            style={{ width: `${Math.min(m.hit_rate, 100)}%` }}
                          />
                        </div>
                        <span className="text-xs text-slate-600 w-12">{m.hit_rate.toFixed(1)}%</span>
                      </div>
                    </div>
                    <div className="text-sm text-emerald-600 w-20 text-right">
                      +{formatDollars(m.savings)}
                    </div>
                  </div>
                ))}
              </div>
            </div>
          </div>
        ) : (
          <div className="text-center py-12 text-slate-500">
            <Database className="w-16 h-16 mx-auto mb-3 opacity-30" />
            <p className="text-base font-medium">{t('costs.cacheNotEnabled')}</p>
            <p className="text-sm mt-1">{t('costs.enableCacheDescription')}</p>
            <button className="mt-4 px-4 py-2 bg-indigo-600 text-white rounded-lg text-sm hover:bg-indigo-700 transition-colors">
              {t('costs.enableCache')}
            </button>
          </div>
        )}
      </CollapsibleSection>

      {/* ===== Hourly Heatmap ===== */}
      <CollapsibleSection title={t('costs.periodAnalysis')} icon={Clock} defaultOpen={false}>
        {hourlyHeatmap ? (
          <div className="space-y-6">
            {/* Heatmap */}
            <div className="bg-white rounded-xl border border-slate-200 p-4">
              <div className="flex items-center justify-between mb-4">
                <div className="flex items-center gap-2">
                  <BarChart3 className="w-4 h-4 text-slate-500" />
                  <h4 className="text-sm font-semibold text-slate-700">{t('costs.heatMap')}</h4>
                </div>
                <div className="flex items-center gap-2 text-xs text-slate-500">
                  <span>{t('costs.low')}</span>
                  <div className="flex gap-0.5">
                    {['bg-emerald-100', 'bg-emerald-200', 'bg-amber-200', 'bg-orange-300', 'bg-rose-400'].map((c, i) => (
                      <div key={i} className={cn('w-4 h-3 rounded-sm', c)} />
                    ))}
                  </div>
                  <span>{t('costs.high')}</span>
                </div>
              </div>
              <div className="overflow-x-auto">
                <div className="min-w-[600px]">
                  {/* Hour labels */}
                  <div className="flex mb-1">
                    <div className="w-12" />
                    {Array.from({ length: 24 }, (_, i) => (
                      <div key={i} className="flex-1 text-center text-xs text-slate-400">
                        {i % 3 === 0 ? `${i}:00` : ''}
                      </div>
                    ))}
                  </div>
                  {/* Heatmap cells */}
                  {[1, 2, 3, 4, 5, 6, 0].map(day => {
                    const dayData = hourlyHeatmap.data.filter(h => h.day === day);
                    const dayName = dayData[0]?.dayName ?? '';
                    return (
                      <div key={day} className="flex items-center mb-0.5">
                        <div className="w-12 text-xs text-slate-500">{dayName}</div>
                        <div className="flex-1 flex gap-0.5">
                          {dayData.map((h) => {
                            const intensity = (h.cost - hourlyHeatmap.min_cost) / (hourlyHeatmap.max_cost - hourlyHeatmap.min_cost);
                            const bgColor = intensity < 0.2 ? 'bg-emerald-100' :
                              intensity < 0.4 ? 'bg-emerald-200' :
                              intensity < 0.6 ? 'bg-amber-200' :
                              intensity < 0.8 ? 'bg-orange-300' : 'bg-rose-400';
                            return (
                              <div
                                key={h.hour}
                                className={cn('flex-1 h-6 rounded-sm cursor-pointer hover:ring-2 hover:ring-indigo-400', bgColor)}
                                title={`${dayName} ${h.hour}:00 - ${formatDollars(h.cost)}`}
                              />
                            );
                          })}
                        </div>
                      </div>
                    );
                  })}
                </div>
              </div>
            </div>

            {/* Peak/Off-peak hours */}
            <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
              <div className="bg-white rounded-xl border border-slate-200 p-4">
                <div className="flex items-center gap-2 mb-3">
                  <TrendingUp className="w-4 h-4 text-rose-500" />
                  <h4 className="text-sm font-semibold text-slate-700">{t('costs.peakHours')}</h4>
                </div>
                <div className="space-y-2">
                  {hourlyHeatmap.peak_hours.slice(0, 5).map((h) => (
                    <div key={`${h.dayName}-${h.hour}`} className="flex items-center justify-between py-1 border-b border-slate-100 last:border-0">
                      <span className="text-sm text-slate-700">{h.dayName} {h.hour}:00-{h.hour + 1}:00</span>
                      <span className="text-sm font-medium text-rose-600">{formatDollars(h.cost)}</span>
                    </div>
                  ))}
                </div>
              </div>
              <div className="bg-white rounded-xl border border-slate-200 p-4">
                <div className="flex items-center gap-2 mb-3">
                  <TrendingDown className="w-4 h-4 text-emerald-500" />
                  <h4 className="text-sm font-semibold text-slate-700">{t('costs.offPeakHours')}</h4>
                </div>
                <div className="space-y-2">
                  {hourlyHeatmap.low_hours.slice(0, 5).map((h) => (
                    <div key={`${h.dayName}-${h.hour}`} className="flex items-center justify-between py-1 border-b border-slate-100 last:border-0">
                      <span className="text-sm text-slate-700">{h.dayName} {h.hour}:00-{h.hour + 1}:00</span>
                      <span className="text-sm font-medium text-emerald-600">{formatDollars(h.cost)}</span>
                    </div>
                  ))}
                </div>
              </div>
            </div>

            {/* Weekday vs Weekend */}
            <div className="bg-slate-50 rounded-xl p-4">
              <div className="flex items-center justify-between">
                <div>
                  <span className="text-sm text-slate-600">{t('costs.weekdayAvg')}</span>
                  <span className="ml-2 text-lg font-semibold text-slate-900">{formatDollars(hourlyHeatmap.weekday_avg)}/{t('costs.perHour')}</span>
                </div>
                <div className="text-slate-300">vs</div>
                <div className="text-right">
                  <span className="text-sm text-slate-600">{t('costs.weekendAvg')}</span>
                  <span className="ml-2 text-lg font-semibold text-slate-900">{formatDollars(hourlyHeatmap.weekend_avg)}/{t('costs.perHour')}</span>
                </div>
              </div>
            </div>
          </div>
        ) : (
          <div className="text-center py-12 text-slate-500">
            <Clock className="w-16 h-16 mx-auto mb-3 opacity-30" />
            <p className="text-base font-medium">{t('costs.noPeriodData')}</p>
            <p className="text-sm mt-1">{t('costs.needsLongerTimeRange')}</p>
          </div>
        )}
      </CollapsibleSection>

      {/* ===== Trend & Prediction ===== */}
      <CollapsibleSection title={t('costs.trendForecast')} icon={TrendingUp} defaultOpen={true}>
        {/* Comparison cards */}
        <div className="grid grid-cols-2 md:grid-cols-4 gap-4 mb-6">
          <ComparisonCard
            title={t('costs.currentVsPrevious')}
            current={totalCost}
            previous={prevTotalCost}
            loading={loading || prevOverviewLoading}
          />
          <ComparisonCard
            title={t('costs.inputTokenCostEstimate')}
            current={microCentsToDollars((overview?.total_input_tokens ?? 0) * 0.003 * 100000000 / 1000)} // ~$0.003/1k tokens
            previous={microCentsToDollars((prevOverview?.total_input_tokens ?? 0) * 0.003 * 100000000 / 1000)}
            loading={loading || prevOverviewLoading}
          />
          <ComparisonCard
            title={t('costs.outputTokenCostEstimate')}
            current={microCentsToDollars((overview?.total_output_tokens ?? 0) * 0.015 * 100000000 / 1000)} // ~$0.015/1k tokens
            previous={microCentsToDollars((prevOverview?.total_output_tokens ?? 0) * 0.015 * 100000000 / 1000)}
            loading={loading || prevOverviewLoading}
          />
          <div className="bg-gradient-to-br from-indigo-600 to-violet-700 rounded-xl p-4 text-white">
            <div className="text-xs text-indigo-200 mb-1">{t('costs.monthlyForecastCost')}</div>
            <div className="text-2xl font-bold">{formatDollars(predictedMonthlyCost)}</div>
            <div className="text-xs text-indigo-200 mt-2">{t('costs.basedOnCurrentTrend', { range: timeRange })}</div>
          </div>
        </div>

        {/* Budget progress */}
        {budget ? (
          <div className="bg-white rounded-xl border border-slate-200 p-4">
            <div className="flex items-center justify-between mb-4">
              <div className="flex items-center gap-2">
                <PiggyBank className="w-4 h-4 text-slate-500" />
                <h4 className="text-sm font-semibold text-slate-700">{t('costs.budgetProgress')}</h4>
              </div>
              <div className="flex items-center gap-2">
                {budget.is_critical && (
                  <span className="px-2 py-0.5 text-xs bg-rose-100 text-rose-700 rounded-full">{t('costs.overBudgetWarning')}</span>
                )}
                {budget.is_warning && !budget.is_critical && (
                  <span className="px-2 py-0.5 text-xs bg-amber-100 text-amber-700 rounded-full">{t('costs.nearBudget')}</span>
                )}
                <span className="text-xs text-slate-500">{t('costs.daysRemaining', { days: budget.days_remaining })}</span>
              </div>
            </div>

            {/* Main progress bar */}
            <div className="mb-6">
              <div className="flex items-center justify-between mb-2">
                <span className="text-sm text-slate-600">
                  {t('costs.used')} <span className="font-semibold text-slate-900">{formatDollars(budget.current_spent)}</span>
                </span>
                <span className="text-sm text-slate-600">
                  {t('costs.budget')} <span className="font-semibold text-slate-900">{formatDollars(budget.monthly_budget)}</span>
                </span>
              </div>
              <div className="h-4 bg-slate-100 rounded-full overflow-hidden relative">
                <div
                  className={cn(
                    "h-full rounded-full transition-all",
                    budget.is_critical ? 'bg-rose-500' :
                    budget.is_warning ? 'bg-amber-500' : 'bg-emerald-500'
                  )}
                  style={{ width: `${Math.min(budget.usage_percentage, 100)}%` }}
                />
                {/* Warning threshold line */}
                <div
                  className="absolute top-0 bottom-0 w-0.5 bg-amber-400"
                  style={{ left: `${budget.warning_threshold}%` }}
                />
                <div
                  className="absolute top-0 bottom-0 w-0.5 bg-rose-400"
                  style={{ left: `${budget.critical_threshold}%` }}
                />
              </div>
              <div className="flex items-center justify-between mt-1">
                <span className="text-xs text-slate-500">{budget.usage_percentage.toFixed(1)}% {t('costs.used')}</span>
                <span className="text-xs text-slate-500">
                  {t('costs.dailyBudgetRemaining')}: {formatDollars(budget.daily_budget_remaining)}
                </span>
              </div>
            </div>

            {/* Projected vs Budget */}
            <div className="grid grid-cols-2 gap-4 mb-4">
              <div className={cn(
                "rounded-lg p-3",
                budget.projected_percentage > 100 ? 'bg-rose-50 border border-rose-200' : 'bg-slate-50'
              )}>
                <div className="text-xs text-slate-500 mb-1">{t('costs.monthEndProjectedCost')}</div>
                <div className={cn(
                  "text-xl font-bold",
                  budget.projected_percentage > 100 ? 'text-rose-600' : 'text-slate-900'
                )}>
                  {formatDollars(budget.projected_month_end)}
                </div>
                <div className="text-xs text-slate-500 mt-1">
                  {t('costs.ofBudget', { percentage: budget.projected_percentage.toFixed(0) })}
                </div>
              </div>
              <div className="bg-slate-50 rounded-lg p-3">
                <div className="text-xs text-slate-500 mb-1">{t('costs.remaining')}</div>
                <div className="text-xl font-bold text-slate-900">
                  {formatDollars(Math.max(0, budget.monthly_budget - budget.current_spent))}
                </div>
                <div className="text-xs text-slate-500 mt-1">
                  {t('costs.withinDays', { days: budget.days_remaining })}
                </div>
              </div>
            </div>

            {/* Team budget allocation */}
            {budget.by_team && budget.by_team.length > 0 && (
              <div className="border-t border-slate-100 pt-4 mt-4">
                <div className="text-xs text-slate-500 mb-3">{t('costs.teamBudgetUsage')}</div>
                <div className="space-y-2">
                  {budget.by_team.map((team) => {
                    const pct = team.budget > 0 ? (team.spent / team.budget) * 100 : 0;
                    return (
                      <div key={team.team} className="flex items-center gap-3">
                        <div className="w-20 text-sm text-slate-700">{team.team}</div>
                        <div className="flex-1 bg-slate-100 rounded-full h-2">
                          <div
                            className={cn(
                              "h-2 rounded-full",
                              pct > 100 ? 'bg-rose-500' : pct > 80 ? 'bg-amber-500' : 'bg-indigo-500'
                            )}
                            style={{ width: `${Math.min(pct, 100)}%` }}
                          />
                        </div>
                        <div className="w-24 text-right text-xs text-slate-600">
                          {formatDollars(team.spent)} / {formatDollars(team.budget)}
                        </div>
                      </div>
                    );
                  })}
                </div>
              </div>
            )}
          </div>
        ) : (
          <div className="bg-white rounded-xl border border-slate-200 p-4">
            <div className="flex items-center justify-between mb-4">
              <div className="flex items-center gap-2">
                <PiggyBank className="w-4 h-4 text-slate-500" />
                <h4 className="text-sm font-semibold text-slate-700">{t('costs.budgetProgress')}</h4>
              </div>
              <span className="text-xs text-slate-500">{t('costs.monthlyBudget')}</span>
            </div>
            <div className="text-center py-8 text-slate-500">
              <PiggyBank className="w-12 h-12 mx-auto mb-2 opacity-30" />
              <p className="text-sm">{t('costs.noBudgetSet')}</p>
              <p className="text-xs mt-1">{t('costs.configureBudgetInSettings')}</p>
            </div>
          </div>
        )}
      </CollapsibleSection>

      {/* ===== Cost Attribution ===== */}
      <CollapsibleSection title={t('costs.costAttribution')} icon={Search} defaultOpen={false} badge={costAnomalies && costAnomalies.length > 0 ? `${costAnomalies.length} ${t('costs.anomalies')}` : undefined}>
        {costAnomalies && costAnomalies.length > 0 ? (
          <div className="space-y-4">
            <div className="text-sm text-slate-600 mb-4">
              {t('costs.costAttributionDescription')}
            </div>
            <div className="space-y-3">
              {costAnomalies.map((anomaly) => (
                <div
                  key={anomaly.time}
                  className={cn(
                    "rounded-xl border p-4",
                    anomaly.cost_change_pct > 0 ? 'bg-rose-50 border-rose-200' : 'bg-emerald-50 border-emerald-200'
                  )}
                >
                  <div className="flex items-start justify-between mb-2">
                    <div className="flex items-center gap-2">
                      {anomaly.cost_change_pct > 0 ? (
                        <ArrowUpRight className="w-5 h-5 text-rose-600" />
                      ) : (
                        <ArrowDownRight className="w-5 h-5 text-emerald-600" />
                      )}
                      <span className={cn(
                        "text-lg font-bold",
                        anomaly.cost_change_pct > 0 ? 'text-rose-600' : 'text-emerald-600'
                      )}>
                        {anomaly.cost_change_pct > 0 ? '+' : ''}{anomaly.cost_change_pct.toFixed(1)}%
                      </span>
                    </div>
                    <span className="text-xs text-slate-500">
                      {new Date(anomaly.time).toLocaleString(getDateLocale(), { timeZone: getTimezone() })}
                    </span>
                  </div>
                  <div className="flex items-center gap-2 mb-2">
                    <span className={cn(
                      "px-2 py-0.5 text-xs rounded-full",
                      anomaly.cause_type === 'model' ? 'bg-purple-100 text-purple-700' :
                      anomaly.cause_type === 'route' ? 'bg-indigo-100 text-indigo-700' :
                      anomaly.cause_type === 'traffic' ? 'bg-blue-100 text-blue-700' :
                      'bg-slate-100 text-slate-700'
                    )}>
                      {anomaly.cause_type === 'model' ? t('costs.causeModel') :
                       anomaly.cause_type === 'route' ? t('costs.causeRoute') :
                       anomaly.cause_type === 'traffic' ? t('costs.causeTraffic') : t('costs.causeOther')}
                    </span>
                    <span className="text-sm font-medium text-slate-700">{anomaly.primary_cause}</span>
                  </div>
                  <p className="text-sm text-slate-600">{anomaly.details}</p>
                  <div className="mt-2 text-xs text-slate-500">
                    {t('costs.impactAmount')}: <span className="font-medium">{formatDollars(anomaly.impact)}</span>
                  </div>
                </div>
              ))}
            </div>
          </div>
        ) : (
          <div className="text-center py-12 text-slate-500">
            <CheckCircle className="w-16 h-16 mx-auto mb-3 opacity-30 text-emerald-400" />
            <p className="text-base font-medium text-emerald-600">{t('costs.costFluctuationNormal')}</p>
            <p className="text-sm mt-1">{t('costs.noSignificantAnomalies')}</p>
          </div>
        )}
      </CollapsibleSection>

      {/* ===== Optimization Suggestions ===== */}
      <CollapsibleSection title={t('costs.smartOptimizationSuggestions')} icon={Sparkles} defaultOpen={true} badge={dynamicSuggestions.length > 0 ? `${dynamicSuggestions.length}` : undefined}>
        {dynamicSuggestions.length > 0 ? (
          <div className="space-y-4">
            {/* High priority suggestions */}
            {dynamicSuggestions.filter(s => s.priority === 'high').length > 0 && (
              <div className="space-y-3">
                <div className="flex items-center gap-2 text-sm font-semibold text-rose-700">
                  <AlertTriangle className="w-4 h-4" />
                  <span>{t('costs.needsAttention')}</span>
                </div>
                {dynamicSuggestions.filter(s => s.priority === 'high').map((s) => (
                  <div key={s.title} className="bg-rose-50 border border-rose-200 rounded-xl p-4">
                    <div className="flex items-start justify-between">
                      <div className="flex-1">
                        <h4 className="text-sm font-semibold text-rose-800">{s.title}</h4>
                        <p className="text-sm text-rose-700 mt-1">{s.description}</p>
                      </div>
                      <span className="px-2 py-1 text-xs bg-rose-100 text-rose-700 rounded-full whitespace-nowrap ml-4">
                        {s.impact}
                      </span>
                    </div>
                  </div>
                ))}
              </div>
            )}

            {/* Medium priority suggestions */}
            {dynamicSuggestions.filter(s => s.priority === 'medium').length > 0 && (
              <div className="space-y-3">
                <div className="flex items-center gap-2 text-sm font-semibold text-amber-700">
                  <Lightbulb className="w-4 h-4" />
                  <span>{t('costs.optimizationSuggestions')}</span>
                </div>
                {dynamicSuggestions.filter(s => s.priority === 'medium').map((s) => (
                  <div key={s.title} className="bg-amber-50 border border-amber-200 rounded-xl p-4">
                    <div className="flex items-start justify-between">
                      <div className="flex-1">
                        <h4 className="text-sm font-semibold text-amber-800">{s.title}</h4>
                        <p className="text-sm text-amber-700 mt-1">{s.description}</p>
                      </div>
                      <span className="px-2 py-1 text-xs bg-amber-100 text-amber-700 rounded-full whitespace-nowrap ml-4">
                        {s.impact}
                      </span>
                    </div>
                  </div>
                ))}
              </div>
            )}

            {/* Low priority suggestions */}
            {dynamicSuggestions.filter(s => s.priority === 'low').length > 0 && (
              <div className="space-y-3">
                <div className="flex items-center gap-2 text-sm font-semibold text-slate-600">
                  <Info className="w-4 h-4" />
                  <span>{t('costs.otherSuggestions')}</span>
                </div>
                {dynamicSuggestions.filter(s => s.priority === 'low').map((s) => (
                  <div key={s.title} className="bg-slate-50 border border-slate-200 rounded-xl p-4">
                    <div className="flex items-start justify-between">
                      <div className="flex-1">
                        <h4 className="text-sm font-semibold text-slate-700">{s.title}</h4>
                        <p className="text-sm text-slate-600 mt-1">{s.description}</p>
                      </div>
                      <span className="px-2 py-1 text-xs bg-slate-100 text-slate-600 rounded-full whitespace-nowrap ml-4">
                        {s.impact}
                      </span>
                    </div>
                  </div>
                ))}
              </div>
            )}
          </div>
        ) : (
          <div className="text-center py-12 text-slate-500">
            <CheckCircle className="w-16 h-16 mx-auto mb-3 opacity-30 text-emerald-400" />
            <p className="text-base font-medium text-emerald-600">{t('costs.costOptimizationGood')}</p>
            <p className="text-sm mt-1">{t('costs.noOptimizationNeeded')}</p>
          </div>
        )}
      </CollapsibleSection>

      {/* Trend Detail Modal */}
      <TrendModal data={trendModalData} onClose={closeTrendModal} />
    </div>
  );
}
