/**
 * Metrics Registry Hooks
 *
 * Provides React Query hooks for accessing the metrics registry.
 * The registry contains all available metrics with their metadata.
 */

import { useQuery, UseQueryOptions } from '@tanstack/react-query';
import {
  metricsApi,
  MetricsRegistryResponse,
  MetricInfo,
  MetricType,
  MetricCategory,
  AggregationOption,
  Aggregation,
} from '@/api/metrics';

/**
 * Hook for fetching the metrics registry
 */
export function useMetricsRegistry(
  options?: Partial<UseQueryOptions<MetricsRegistryResponse, Error>>
) {
  return useQuery<MetricsRegistryResponse, Error>({
    queryKey: ['metrics', 'registry'],
    queryFn: () => metricsApi.getRegistry(),
    staleTime: 5 * 60 * 1000, // 5 minutes - registry rarely changes
    gcTime: 30 * 60 * 1000, // 30 minutes cache
    ...options,
  });
}

/**
 * Hook for getting metrics by category
 */
export function useMetricsByCategory(category: MetricCategory) {
  const { data, ...rest } = useMetricsRegistry();

  const metrics = data?.metrics.filter((m) => m.category === category) ?? [];

  return {
    metrics,
    ...rest,
  };
}

/**
 * Hook for getting a single metric by name
 */
export function useMetricInfo(metricName: string) {
  const { data, ...rest } = useMetricsRegistry();

  const metric = data?.metrics.find((m) => m.name === metricName);

  return {
    metric,
    ...rest,
  };
}

/**
 * Hook for getting available aggregations for a metric type
 */
export function useAggregations(metricType: MetricType) {
  const { data, ...rest } = useMetricsRegistry();

  let aggregations: AggregationOption[] = [];
  if (data?.aggregations) {
    switch (metricType) {
      case 'counter':
        aggregations = data.aggregations.counter;
        break;
      case 'gauge':
        aggregations = data.aggregations.gauge;
        break;
      case 'histogram':
        aggregations = data.aggregations.histogram;
        break;
      default:
        aggregations = data.aggregations.gauge; // Default to gauge aggregations
    }
  }

  return {
    aggregations,
    ...rest,
  };
}

/**
 * Get default aggregation for a metric type
 */
export function getDefaultAggregation(metricType: MetricType): Aggregation {
  switch (metricType) {
    case 'counter':
      return 'rate';
    case 'gauge':
      return 'avg';
    case 'histogram':
      return 'p95';
    default:
      return 'avg';
  }
}

/**
 * Get category display info
 */
export const CATEGORY_ICONS: Record<MetricCategory, string> = {
  core: '📊',
  api_key: '🔑',
  security: '🛡️',
  guardrails: '🚧',
  prompt: '💬',
  transform: '🔄',
  cache: '💾',
  quota: '📈',
  routing: '🔀',
  provider: '🔌',
  logging: '📝',
  system: '⚙️',
};

/**
 * Helper to group metrics by category
 */
export function groupMetricsByCategory(
  metrics: MetricInfo[]
): Record<MetricCategory, MetricInfo[]> {
  const groups: Record<MetricCategory, MetricInfo[]> = {
    core: [],
    api_key: [],
    security: [],
    guardrails: [],
    prompt: [],
    transform: [],
    cache: [],
    quota: [],
    routing: [],
    provider: [],
    logging: [],
    system: [],
  };

  for (const metric of metrics) {
    if (groups[metric.category]) {
      groups[metric.category].push(metric);
    }
  }

  return groups;
}

/**
 * Category display order
 */
export const CATEGORY_ORDER: MetricCategory[] = [
  'core',
  'api_key',
  'security',
  'guardrails',
  'prompt',
  'transform',
  'cache',
  'quota',
  'routing',
  'provider',
  'logging',
  'system',
];
