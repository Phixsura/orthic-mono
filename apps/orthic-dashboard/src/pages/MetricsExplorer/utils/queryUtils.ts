/**
 * Query Utilities for Metrics Explorer
 */

import type { Query, FilterRow } from '@/types/metricsExplorer';

/**
 * Generate next query refId (A, B, C, ..., Z, AA, AB, ...)
 */
export function getNextRefId(queries: Query[]): string {
  if (queries.length === 0) return 'A';
  const usedRefIds = new Set(queries.map((q) => q.refId));
  // Try single letters first
  for (let i = 0; i < 26; i++) {
    const refId = String.fromCharCode(65 + i);
    if (!usedRefIds.has(refId)) return refId;
  }
  // Then try double letters (AA, AB, ...)
  for (let i = 0; i < 26; i++) {
    for (let j = 0; j < 26; j++) {
      const refId = String.fromCharCode(65 + i) + String.fromCharCode(65 + j);
      if (!usedRefIds.has(refId)) return refId;
    }
  }
  return `Q${queries.length + 1}`;
}

/**
 * Create a new query with default values
 */
export function createDefaultQuery(refId: string): Query {
  return {
    id: `query-${Date.now()}-${Math.random().toString(36).slice(2, 9)}`,
    refId,
    mode: 'builder',
    metric: 'orthic_gateway_requests_total',
    groupBy: [],
    filters: [],
    operations: [],
    promql: '',
    legendFormat: '', // Empty means auto-generate from labels
    visible: true,
    collapsed: false,
    // Query options defaults
    minInterval: 'auto',
    queryType: 'range',
  };
}

/**
 * Apply legend format template with tag variables
 * Supports two formats:
 *   1. {{label}} - Grafana-style (recommended)
 *   2. $tag_xxx - Legacy format
 * Examples:
 *   "{{provider}} - {{model}}" → "openai - gpt-4"
 *   "$tag_provider - $tag_model" → "openai - gpt-4"
 */
export function applyLegendFormat(format: string, labels: Record<string, string>): string {
  if (!format) return '';

  // First apply {{label}} format (Grafana-style)
  let result = format.replace(/\{\{(\w+)\}\}/g, (match, labelName) => {
    return labels[labelName] ?? match;
  });

  // Then apply $tag_xxx format (legacy)
  result = result.replace(/\$tag_(\w+)/g, (match, labelName) => {
    return labels[labelName] ?? match;
  });

  return result;
}

/**
 * Convert FilterRow array to backend-compatible filters format.
 * Backend only supports '=' (single value) and '=~' (regex via multiple values).
 * For unsupported operators, we skip them (they would need backend support).
 *
 * @param filterRows - Array of filter rows from the UI
 * @returns Record<string, string | string[]> compatible with backend API
 */
export function convertFiltersToBackendFormat(
  filterRows: FilterRow[]
): Record<string, string | string[]> | undefined {
  const filters: Record<string, string | string[]> = {};

  for (const row of filterRows) {
    if (!row.label || !row.value) continue;

    // Backend only supports '=' and '=~' operators
    // For other operators, we would need to use raw PromQL mode
    if (row.operator === '=' || row.operator === '!=' || row.operator === '=~' || row.operator === '!~') {
      // For '=' operator, use single value
      // For '=~' operator, we'll use single value as well (backend will handle it)
      // Note: '!=' and '!~' would need proper backend support for label matchers
      if (row.operator === '=' || row.operator === '=~') {
        filters[row.label] = row.value;
      }
      // Skip != and !~ for now as backend doesn't fully support them
    }
    // Skip >, <, >=, <= operators as they require backend changes
  }

  return Object.keys(filters).length > 0 ? filters : undefined;
}

/**
 * Get display name for a metric series based on labels and group_by
 */
export function getSeriesDisplayName(
  labels: Record<string, string>,
  groupBy: string[],
  metricName: string,
  metricDisplayName?: string
): string {
  // If no group by, show metric display name
  if (groupBy.length === 0) {
    return metricDisplayName || metricName.replace('orthic_gateway_', '').replace(/_/g, ' ');
  }

  // Build label string from group_by fields
  const labelParts = groupBy.map((key) => labels[key]).filter(Boolean);

  if (labelParts.length === 0) {
    return metricDisplayName || metricName;
  }

  return labelParts.join(' / ');
}
