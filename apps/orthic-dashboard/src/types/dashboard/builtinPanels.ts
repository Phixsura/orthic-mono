/**
 * Built-in Dashboard Panel Definitions
 *
 * Defines the standard Panel configurations for 5 built-in dashboards:
 * - Overview: System health at a glance
 * - Traffic: Request volume by dimension
 * - Performance: Latency and throughput analysis
 * - Costs: Token consumption and cost attribution
 * - Security: Errors, auth, guardrails, quotas
 *
 * Each panel uses the standard Panel type and can be:
 * - Rendered by PanelCard
 * - Cloned to custom dashboards
 * - Filtered via global DashboardFilterContext
 */

import type { Panel, PanelQuery, GridPosition } from './core';
import type { Aggregation } from '@/api/metrics';
import { METRICS, LABELS } from '@/api/metrics';

// ==================== Types ====================

export type BuiltInDashboardId = 'overview' | 'traffic' | 'performance' | 'costs' | 'security' | 'reliability' | 'end-users';

export interface BuiltInDashboardConfig {
  id: BuiltInDashboardId;
  titleKey: string;
  descriptionKey: string;
  panels: Panel[];
}

export interface DrilldownConfig {
  /** Target tab to navigate to */
  targetTab?: BuiltInDashboardId;
  /** Filter dimension to set on click */
  filterDimension?: string;
  /** Whether clicking opens a detail panel */
  openDetail?: boolean;
}

// ==================== Helper Functions ====================

let panelIdCounter = 0;
let queryIdCounter = 0;

function resetCounters(): void {
  panelIdCounter = 0;
  queryIdCounter = 0;
}

function createPanelId(prefix: string): string {
  return `builtin_${prefix}_${++panelIdCounter}`;
}

function createQueryId(): string {
  return `bq_${++queryIdCounter}`;
}

function createQuery(
  metric: string,
  aggregation: Aggregation,
  options?: {
    groupBy?: string[];
    filters?: Record<string, string | string[]>;
    legend?: string;
    color?: string;
  }
): PanelQuery {
  return {
    id: createQueryId(),
    metric,
    aggregation,
    groupBy: options?.groupBy,
    filters: options?.filters,
    legend: options?.legend,
    color: options?.color,
  };
}

function gridPos(x: number, y: number, w: number, h: number): GridPosition {
  return { x, y, w, h };
}

// ==================== Overview Dashboard (12 Panels → moved Provider/System to Reliability) ====================

function createOverviewPanels(): Panel[] {
  resetCounters();
  const panels: Panel[] = [];

  // Row 1: KPI Cards (h=6)
  // Panel 1: Total Requests
  panels.push({
    id: createPanelId('overview'),
    title: 'Total Requests',
    type: 'stat',
    gridPos: gridPos(0, 0, 4, 6),
    queries: [createQuery(METRICS.REQUESTS_TOTAL, 'sum', { legend: 'Requests' })],
    options: {
      type: 'stat',
      options: {
        colorMode: 'value',
        graphMode: 'area',
        textMode: 'auto',
        decimals: 0,
      },
    },
  });

  // Panel 2: Error Count (changed from Success Rate - avg on counter doesn't yield percentage)
  panels.push({
    id: createPanelId('overview'),
    title: 'Error Count',
    type: 'stat',
    gridPos: gridPos(4, 0, 4, 6),
    queries: [
      createQuery(METRICS.REQUESTS_TOTAL, 'sum', {
        filters: { [LABELS.STATUS]: 'error' },
        legend: 'Errors',
      }),
    ],
    options: {
      type: 'stat',
      options: {
        colorMode: 'value',
        graphMode: 'area',
        textMode: 'auto',
        decimals: 0,
        thresholds: [
          { value: 0, color: '#4caf50' },
          { value: 10, color: '#ff9800' },
          { value: 100, color: '#f44336' },
        ],
      },
    },
  });

  // Panel 3: P50 Latency
  panels.push({
    id: createPanelId('overview'),
    title: 'P50 Latency',
    type: 'stat',
    gridPos: gridPos(8, 0, 4, 6),
    queries: [createQuery(METRICS.REQUEST_DURATION_SECONDS, 'p50', { legend: 'P50' })],
    options: {
      type: 'stat',
      options: {
        colorMode: 'value',
        graphMode: 'none',
        textMode: 'auto',
        unit: 'ms',
        decimals: 0,
      },
    },
  });

  // Panel 4: P99 Latency
  panels.push({
    id: createPanelId('overview'),
    title: 'P99 Latency',
    type: 'stat',
    gridPos: gridPos(12, 0, 4, 6),
    queries: [createQuery(METRICS.REQUEST_DURATION_SECONDS, 'p99', { legend: 'P99' })],
    options: {
      type: 'stat',
      options: {
        colorMode: 'value',
        graphMode: 'none',
        textMode: 'auto',
        unit: 'ms',
        decimals: 0,
        thresholds: [
          { value: 0, color: '#4caf50' },
          { value: 500, color: '#ff9800' },
          { value: 2000, color: '#f44336' },
        ],
      },
    },
  });

  // Panel 5: Total Tokens
  panels.push({
    id: createPanelId('overview'),
    title: 'Total Tokens',
    type: 'stat',
    gridPos: gridPos(16, 0, 4, 6),
    queries: [createQuery(METRICS.TOKENS_TOTAL, 'sum', { legend: 'Tokens' })],
    options: {
      type: 'stat',
      options: {
        colorMode: 'none',
        graphMode: 'area',
        textMode: 'auto',
        decimals: 0,
      },
    },
  });

  // Panel 6: Total Cost
  panels.push({
    id: createPanelId('overview'),
    title: 'Total Cost',
    type: 'stat',
    gridPos: gridPos(20, 0, 4, 6),
    queries: [createQuery(METRICS.COST_MICRO_CENTS_TOTAL, 'sum', { legend: 'Cost' })],
    options: {
      type: 'stat',
      options: {
        colorMode: 'none',
        graphMode: 'area',
        textMode: 'auto',
        unit: '$',
        decimals: 2,
      },
    },
  });

  // Row 2: Core Time Series (h=10)
  // Panel 7: Request Trend
  panels.push({
    id: createPanelId('overview'),
    title: 'Request Trend',
    type: 'timeseries',
    gridPos: gridPos(0, 6, 12, 10),
    queries: [
      createQuery(METRICS.REQUESTS_TOTAL, 'rate', {
        groupBy: [LABELS.STATUS],
        legend: '{{status}}',
      }),
    ],
    options: {
      type: 'timeseries',
      options: {
        style: 'area',
        showLegend: true,
        legendPosition: 'bottom',
        stacked: true,
        fill: 0.3,
        lineWidth: 2,
        pointSize: 0,
        yAxisLabel: 'Requests/s',
      },
    },
  });

  // Panel 8: Latency Trend (P50/P95/P99)
  panels.push({
    id: createPanelId('overview'),
    title: 'Latency Trend',
    type: 'timeseries',
    gridPos: gridPos(12, 6, 12, 10),
    queries: [
      createQuery(METRICS.REQUEST_DURATION_SECONDS, 'p50', { legend: 'P50', color: '#4caf50' }),
      createQuery(METRICS.REQUEST_DURATION_SECONDS, 'p95', { legend: 'P95', color: '#ff9800' }),
      createQuery(METRICS.REQUEST_DURATION_SECONDS, 'p99', { legend: 'P99', color: '#f44336' }),
    ],
    options: {
      type: 'timeseries',
      options: {
        style: 'line',
        showLegend: true,
        legendPosition: 'bottom',
        stacked: false,
        fill: 0.1,
        lineWidth: 2,
        pointSize: 0,
        yAxisLabel: 'Latency (ms)',
        yAxisUnit: 'ms',
      },
    },
  });

  // Row 3: Secondary Time Series (h=10)
  // Panel 9: Token Consumption Trend
  panels.push({
    id: createPanelId('overview'),
    title: 'Token Consumption',
    type: 'timeseries',
    gridPos: gridPos(0, 16, 12, 10),
    queries: [
      createQuery(METRICS.TOKENS_TOTAL, 'rate', {
        groupBy: [LABELS.TOKEN_TYPE],
        legend: '{{token_type}}',
      }),
    ],
    options: {
      type: 'timeseries',
      options: {
        style: 'area',
        showLegend: true,
        legendPosition: 'bottom',
        stacked: true,
        fill: 0.3,
        lineWidth: 2,
        pointSize: 0,
        yAxisLabel: 'Tokens/s',
      },
    },
  });

  // Panel 10: Cost Trend by Provider
  panels.push({
    id: createPanelId('overview'),
    title: 'Cost by Provider',
    type: 'timeseries',
    gridPos: gridPos(12, 16, 12, 10),
    queries: [
      createQuery(METRICS.COST_MICRO_CENTS_TOTAL, 'rate', {
        groupBy: [LABELS.PROVIDER],
        legend: '{{provider}}',
      }),
    ],
    options: {
      type: 'timeseries',
      options: {
        style: 'area',
        showLegend: true,
        legendPosition: 'bottom',
        stacked: true,
        fill: 0.3,
        lineWidth: 2,
        pointSize: 0,
        yAxisLabel: 'Cost/s',
        yAxisUnit: '$',
      },
    },
  });

  // Row 4: Distribution + Rankings (h=10)
  // Panel 11: Error Distribution
  panels.push({
    id: createPanelId('overview'),
    title: 'Error Distribution',
    type: 'pie',
    gridPos: gridPos(0, 26, 8, 10),
    queries: [
      createQuery(METRICS.REQUESTS_TOTAL, 'sum', {
        filters: { [LABELS.STATUS]: 'error' },
        groupBy: [LABELS.ERROR_TYPE],
        legend: '{{error_type}}',
      }),
    ],
    options: {
      type: 'pie',
      options: {
        showLegend: true,
        legendPosition: 'right',
        showLabels: true,
        donut: true,
      },
    },
  });

  // Panel 12: Top Routes
  panels.push({
    id: createPanelId('overview'),
    title: 'Top Routes',
    type: 'table',
    gridPos: gridPos(8, 26, 16, 10),
    queries: [
      createQuery(METRICS.REQUESTS_TOTAL, 'sum', {
        groupBy: [LABELS.ROUTE_ID],
      }),
    ],
    options: {
      type: 'table',
      options: {
        showLegend: false,
      },
    },
  });

  return panels;
}

// ==================== Traffic Dashboard (12 Panels) ====================

function createTrafficPanels(): Panel[] {
  resetCounters();
  const panels: Panel[] = [];

  // Row 1: KPI Cards (h=6)
  panels.push({
    id: createPanelId('traffic'),
    title: 'Total Requests',
    type: 'stat',
    gridPos: gridPos(0, 0, 4, 6),
    queries: [createQuery(METRICS.REQUESTS_TOTAL, 'sum', { legend: 'Requests' })],
    options: {
      type: 'stat',
      options: { colorMode: 'value', graphMode: 'area', textMode: 'auto', decimals: 0 },
    },
  });

  panels.push({
    id: createPanelId('traffic'),
    title: 'Active Routes',
    type: 'stat',
    gridPos: gridPos(4, 0, 4, 6),
    queries: [createQuery(METRICS.ROUTE_MATCHES_TOTAL, 'count_distinct', { groupBy: [LABELS.ROUTE_ID], legend: 'Routes' })],
    options: {
      type: 'stat',
      options: { colorMode: 'none', graphMode: 'none', textMode: 'auto', decimals: 0 },
    },
  });

  panels.push({
    id: createPanelId('traffic'),
    title: 'Active API Keys',
    type: 'stat',
    gridPos: gridPos(8, 0, 4, 6),
    queries: [createQuery(METRICS.API_KEY_REQUESTS_TOTAL, 'count_distinct', { groupBy: [LABELS.API_KEY_ID], legend: 'API Keys' })],
    options: {
      type: 'stat',
      options: { colorMode: 'none', graphMode: 'none', textMode: 'auto', decimals: 0 },
    },
  });

  panels.push({
    id: createPanelId('traffic'),
    title: 'Total Tokens',
    type: 'stat',
    gridPos: gridPos(12, 0, 4, 6),
    queries: [createQuery(METRICS.TOKENS_TOTAL, 'sum', { legend: 'Tokens' })],
    options: {
      type: 'stat',
      options: { colorMode: 'none', graphMode: 'area', textMode: 'auto', decimals: 0 },
    },
  });

  panels.push({
    id: createPanelId('traffic'),
    title: 'Input Tokens',
    type: 'stat',
    gridPos: gridPos(16, 0, 4, 6),
    queries: [createQuery(METRICS.TOKENS_TOTAL, 'sum', { filters: { [LABELS.TOKEN_TYPE]: 'input' }, legend: 'Input' })],
    options: {
      type: 'stat',
      options: { colorMode: 'none', graphMode: 'none', textMode: 'auto', decimals: 0 },
    },
  });

  panels.push({
    id: createPanelId('traffic'),
    title: 'Output Tokens',
    type: 'stat',
    gridPos: gridPos(20, 0, 4, 6),
    queries: [createQuery(METRICS.TOKENS_TOTAL, 'sum', { filters: { [LABELS.TOKEN_TYPE]: 'output' }, legend: 'Output' })],
    options: {
      type: 'stat',
      options: { colorMode: 'none', graphMode: 'none', textMode: 'auto', decimals: 0 },
    },
  });

  // Row 2: Request Trends by Dimension (h=10)
  panels.push({
    id: createPanelId('traffic'),
    title: 'Requests by Route',
    type: 'timeseries',
    gridPos: gridPos(0, 6, 12, 10),
    queries: [
      createQuery(METRICS.REQUESTS_TOTAL, 'rate', {
        groupBy: [LABELS.ROUTE_ID],
        legend: '{{route_id}}',
      }),
    ],
    options: {
      type: 'timeseries',
      options: {
        style: 'area',
        showLegend: true,
        legendPosition: 'bottom',
        stacked: true,
        fill: 0.3,
        lineWidth: 2,
        pointSize: 0,
        yAxisLabel: 'Requests/s',
      },
    },
  });

  panels.push({
    id: createPanelId('traffic'),
    title: 'Requests by API Key',
    type: 'timeseries',
    gridPos: gridPos(12, 6, 12, 10),
    queries: [
      createQuery(METRICS.API_KEY_REQUESTS_TOTAL, 'rate', {
        groupBy: [LABELS.API_KEY_ID],
        legend: '{{api_key_id}}',
      }),
    ],
    options: {
      type: 'timeseries',
      options: {
        style: 'area',
        showLegend: true,
        legendPosition: 'bottom',
        stacked: true,
        fill: 0.3,
        lineWidth: 2,
        pointSize: 0,
        yAxisLabel: 'Requests/s',
      },
    },
  });

  // Row 3: More Trends (h=10)
  panels.push({
    id: createPanelId('traffic'),
    title: 'Requests by Provider',
    type: 'timeseries',
    gridPos: gridPos(0, 16, 12, 10),
    queries: [
      createQuery(METRICS.PROVIDER_REQUESTS_TOTAL, 'rate', {
        groupBy: [LABELS.PROVIDER],
        legend: '{{provider}}',
      }),
    ],
    options: {
      type: 'timeseries',
      options: {
        style: 'area',
        showLegend: true,
        legendPosition: 'bottom',
        stacked: true,
        fill: 0.3,
        lineWidth: 2,
        pointSize: 0,
        yAxisLabel: 'Requests/s',
      },
    },
  });

  panels.push({
    id: createPanelId('traffic'),
    title: 'Requests by Model',
    type: 'timeseries',
    gridPos: gridPos(12, 16, 12, 10),
    queries: [
      createQuery(METRICS.REQUESTS_TOTAL, 'rate', {
        groupBy: [LABELS.MODEL],
        legend: '{{model}}',
      }),
    ],
    options: {
      type: 'timeseries',
      options: {
        style: 'area',
        showLegend: true,
        legendPosition: 'bottom',
        stacked: true,
        fill: 0.3,
        lineWidth: 2,
        pointSize: 0,
        yAxisLabel: 'Requests/s',
      },
    },
  });

  // Row 4: Distribution + Table (h=10)
  panels.push({
    id: createPanelId('traffic'),
    title: 'Route Distribution',
    type: 'pie',
    gridPos: gridPos(0, 26, 8, 10),
    queries: [
      createQuery(METRICS.REQUESTS_TOTAL, 'sum', {
        groupBy: [LABELS.ROUTE_ID],
        legend: '{{route_id}}',
      }),
    ],
    options: {
      type: 'pie',
      options: { showLegend: true, legendPosition: 'right', showLabels: true, donut: true },
    },
  });

  panels.push({
    id: createPanelId('traffic'),
    title: 'Traffic Details',
    type: 'table',
    gridPos: gridPos(8, 26, 16, 10),
    queries: [
      createQuery(METRICS.REQUESTS_TOTAL, 'sum', {
        groupBy: [LABELS.ROUTE_ID, LABELS.PROVIDER, LABELS.MODEL],
      }),
    ],
    options: { type: 'table', options: { showLegend: false } },
  });

  return panels;
}

// ==================== Performance Dashboard (12 Panels) ====================

function createPerformancePanels(): Panel[] {
  resetCounters();
  const panels: Panel[] = [];

  // Row 1: Latency KPIs (h=6)
  panels.push({
    id: createPanelId('perf'),
    title: 'P50 Latency',
    type: 'stat',
    gridPos: gridPos(0, 0, 4, 6),
    queries: [createQuery(METRICS.REQUEST_DURATION_SECONDS, 'p50', { legend: 'P50' })],
    options: {
      type: 'stat',
      options: { colorMode: 'value', graphMode: 'none', textMode: 'auto', unit: 'ms', decimals: 0 },
    },
  });

  panels.push({
    id: createPanelId('perf'),
    title: 'P90 Latency',
    type: 'stat',
    gridPos: gridPos(4, 0, 4, 6),
    queries: [createQuery(METRICS.REQUEST_DURATION_SECONDS, 'p90', { legend: 'P90' })],
    options: {
      type: 'stat',
      options: { colorMode: 'value', graphMode: 'none', textMode: 'auto', unit: 'ms', decimals: 0 },
    },
  });

  panels.push({
    id: createPanelId('perf'),
    title: 'P95 Latency',
    type: 'stat',
    gridPos: gridPos(8, 0, 4, 6),
    queries: [createQuery(METRICS.REQUEST_DURATION_SECONDS, 'p95', { legend: 'P95' })],
    options: {
      type: 'stat',
      options: { colorMode: 'value', graphMode: 'none', textMode: 'auto', unit: 'ms', decimals: 0 },
    },
  });

  panels.push({
    id: createPanelId('perf'),
    title: 'P99 Latency',
    type: 'stat',
    gridPos: gridPos(12, 0, 4, 6),
    queries: [createQuery(METRICS.REQUEST_DURATION_SECONDS, 'p99', { legend: 'P99' })],
    options: {
      type: 'stat',
      options: {
        colorMode: 'value',
        graphMode: 'none',
        textMode: 'auto',
        unit: 'ms',
        decimals: 0,
        thresholds: [
          { value: 0, color: '#4caf50' },
          { value: 1000, color: '#ff9800' },
          { value: 3000, color: '#f44336' },
        ],
      },
    },
  });

  // Timeout Count (changed from Timeout Rate - avg on counter doesn't yield percentage)
  panels.push({
    id: createPanelId('perf'),
    title: 'Timeouts',
    type: 'stat',
    gridPos: gridPos(16, 0, 4, 6),
    queries: [
      createQuery(METRICS.REQUESTS_TOTAL, 'sum', {
        filters: { [LABELS.ERROR_TYPE]: 'timeout' },
        legend: 'Timeouts',
      }),
    ],
    options: {
      type: 'stat',
      options: {
        colorMode: 'value',
        graphMode: 'area',
        textMode: 'auto',
        decimals: 0,
        thresholds: [
          { value: 0, color: '#4caf50' },
          { value: 5, color: '#ff9800' },
          { value: 20, color: '#f44336' },
        ],
      },
    },
  });

  panels.push({
    id: createPanelId('perf'),
    title: 'Throughput',
    type: 'stat',
    gridPos: gridPos(20, 0, 4, 6),
    queries: [createQuery(METRICS.REQUESTS_TOTAL, 'rate', { legend: 'Throughput' })],
    options: {
      type: 'stat',
      options: { colorMode: 'none', graphMode: 'area', textMode: 'auto', unit: 'req/s', decimals: 1 },
    },
  });

  // Row 2: Latency Trends (h=10)
  panels.push({
    id: createPanelId('perf'),
    title: 'Global Latency Percentiles',
    type: 'timeseries',
    gridPos: gridPos(0, 6, 12, 10),
    queries: [
      createQuery(METRICS.REQUEST_DURATION_SECONDS, 'p50', { legend: 'P50', color: '#4caf50' }),
      createQuery(METRICS.REQUEST_DURATION_SECONDS, 'p95', { legend: 'P95', color: '#ff9800' }),
      createQuery(METRICS.REQUEST_DURATION_SECONDS, 'p99', { legend: 'P99', color: '#f44336' }),
    ],
    options: {
      type: 'timeseries',
      options: {
        style: 'line',
        showLegend: true,
        legendPosition: 'bottom',
        stacked: false,
        fill: 0.1,
        lineWidth: 2,
        pointSize: 0,
        yAxisLabel: 'Latency (ms)',
        yAxisUnit: 'ms',
      },
    },
  });

  panels.push({
    id: createPanelId('perf'),
    title: 'Latency by Provider',
    type: 'timeseries',
    gridPos: gridPos(12, 6, 12, 10),
    queries: [
      createQuery(METRICS.PROVIDER_DURATION_SECONDS, 'p95', {
        groupBy: [LABELS.PROVIDER],
        legend: '{{provider}}',
      }),
    ],
    options: {
      type: 'timeseries',
      options: {
        style: 'line',
        showLegend: true,
        legendPosition: 'bottom',
        stacked: false,
        fill: 0.1,
        lineWidth: 2,
        pointSize: 0,
        yAxisLabel: 'P95 Latency (ms)',
        yAxisUnit: 'ms',
      },
    },
  });

  // Row 3: Latency by Dimension (h=10)
  panels.push({
    id: createPanelId('perf'),
    title: 'Latency by Route',
    type: 'timeseries',
    gridPos: gridPos(0, 16, 12, 10),
    queries: [
      createQuery(METRICS.REQUEST_DURATION_SECONDS, 'p95', {
        groupBy: [LABELS.ROUTE_ID],
        legend: '{{route_id}}',
      }),
    ],
    options: {
      type: 'timeseries',
      options: {
        style: 'line',
        showLegend: true,
        legendPosition: 'bottom',
        stacked: false,
        fill: 0.1,
        lineWidth: 2,
        pointSize: 0,
        yAxisLabel: 'P95 Latency (ms)',
        yAxisUnit: 'ms',
      },
    },
  });

  panels.push({
    id: createPanelId('perf'),
    title: 'Latency by Model',
    type: 'timeseries',
    gridPos: gridPos(12, 16, 12, 10),
    queries: [
      createQuery(METRICS.REQUEST_DURATION_SECONDS, 'p95', {
        groupBy: [LABELS.MODEL],
        legend: '{{model}}',
      }),
    ],
    options: {
      type: 'timeseries',
      options: {
        style: 'line',
        showLegend: true,
        legendPosition: 'bottom',
        stacked: false,
        fill: 0.1,
        lineWidth: 2,
        pointSize: 0,
        yAxisLabel: 'P95 Latency (ms)',
        yAxisUnit: 'ms',
      },
    },
  });

  // Row 4: Throughput + Rankings (h=10)
  panels.push({
    id: createPanelId('perf'),
    title: 'Throughput Trend',
    type: 'timeseries',
    gridPos: gridPos(0, 26, 8, 10),
    queries: [
      createQuery(METRICS.REQUESTS_TOTAL, 'rate', { legend: 'Throughput' }),
    ],
    options: {
      type: 'timeseries',
      options: {
        style: 'area',
        showLegend: false,
        stacked: false,
        fill: 0.3,
        lineWidth: 2,
        pointSize: 0,
        yAxisLabel: 'Requests/s',
      },
    },
  });

  panels.push({
    id: createPanelId('perf'),
    title: 'Latency Rankings',
    type: 'table',
    gridPos: gridPos(8, 26, 16, 10),
    queries: [
      createQuery(METRICS.REQUEST_DURATION_SECONDS, 'p99', {
        groupBy: [LABELS.ROUTE_ID, LABELS.MODEL],
      }),
    ],
    options: { type: 'table', options: { showLegend: false } },
  });

  // Row 5: TTFT (Time to First Token) - Critical for streaming UX (h=10)
  panels.push({
    id: createPanelId('perf'),
    title: 'TTFT P50',
    type: 'stat',
    gridPos: gridPos(0, 36, 4, 6),
    queries: [createQuery(METRICS.TIME_TO_FIRST_TOKEN_SECONDS, 'p50', { legend: 'TTFT P50' })],
    options: {
      type: 'stat',
      options: {
        colorMode: 'value',
        graphMode: 'none',
        textMode: 'auto',
        unit: 'ms',
        decimals: 0,
        thresholds: [
          { value: 0, color: '#4caf50' },
          { value: 200, color: '#ff9800' },
          { value: 500, color: '#f44336' },
        ],
      },
    },
  });

  panels.push({
    id: createPanelId('perf'),
    title: 'TTFT P99',
    type: 'stat',
    gridPos: gridPos(4, 36, 4, 6),
    queries: [createQuery(METRICS.TIME_TO_FIRST_TOKEN_SECONDS, 'p99', { legend: 'TTFT P99' })],
    options: {
      type: 'stat',
      options: {
        colorMode: 'value',
        graphMode: 'none',
        textMode: 'auto',
        unit: 'ms',
        decimals: 0,
        thresholds: [
          { value: 0, color: '#4caf50' },
          { value: 500, color: '#ff9800' },
          { value: 1000, color: '#f44336' },
        ],
      },
    },
  });

  panels.push({
    id: createPanelId('perf'),
    title: 'TTFT Trend',
    type: 'timeseries',
    gridPos: gridPos(8, 36, 16, 10),
    queries: [
      createQuery(METRICS.TIME_TO_FIRST_TOKEN_SECONDS, 'p50', { legend: 'P50', color: '#4caf50' }),
      createQuery(METRICS.TIME_TO_FIRST_TOKEN_SECONDS, 'p95', { legend: 'P95', color: '#ff9800' }),
      createQuery(METRICS.TIME_TO_FIRST_TOKEN_SECONDS, 'p99', { legend: 'P99', color: '#f44336' }),
    ],
    options: {
      type: 'timeseries',
      options: {
        style: 'line',
        showLegend: true,
        legendPosition: 'bottom',
        stacked: false,
        fill: 0.1,
        lineWidth: 2,
        pointSize: 0,
        yAxisLabel: 'TTFT (ms)',
        yAxisUnit: 'ms',
      },
    },
  });

  panels.push({
    id: createPanelId('perf'),
    title: 'TTFT by Provider',
    type: 'timeseries',
    gridPos: gridPos(0, 46, 12, 10),
    queries: [
      createQuery(METRICS.TIME_TO_FIRST_TOKEN_SECONDS, 'p95', {
        groupBy: [LABELS.PROVIDER],
        legend: '{{provider}}',
      }),
    ],
    options: {
      type: 'timeseries',
      options: {
        style: 'line',
        showLegend: true,
        legendPosition: 'bottom',
        stacked: false,
        fill: 0.1,
        lineWidth: 2,
        pointSize: 0,
        yAxisLabel: 'P95 TTFT (ms)',
        yAxisUnit: 'ms',
      },
    },
  });

  panels.push({
    id: createPanelId('perf'),
    title: 'TTFT by Model',
    type: 'timeseries',
    gridPos: gridPos(12, 46, 12, 10),
    queries: [
      createQuery(METRICS.TIME_TO_FIRST_TOKEN_SECONDS, 'p95', {
        groupBy: [LABELS.MODEL],
        legend: '{{model}}',
      }),
    ],
    options: {
      type: 'timeseries',
      options: {
        style: 'line',
        showLegend: true,
        legendPosition: 'bottom',
        stacked: false,
        fill: 0.1,
        lineWidth: 2,
        pointSize: 0,
        yAxisLabel: 'P95 TTFT (ms)',
        yAxisUnit: 'ms',
      },
    },
  });

  return panels;
}

// ==================== Costs Dashboard (12 Panels) ====================

function createCostsPanels(): Panel[] {
  resetCounters();
  const panels: Panel[] = [];

  // Row 1: Cost KPIs (h=6)
  panels.push({
    id: createPanelId('costs'),
    title: 'Total Cost',
    type: 'stat',
    gridPos: gridPos(0, 0, 4, 6),
    queries: [createQuery(METRICS.COST_MICRO_CENTS_TOTAL, 'sum', { legend: 'Cost' })],
    options: {
      type: 'stat',
      options: { colorMode: 'none', graphMode: 'area', textMode: 'auto', unit: '$', decimals: 2 },
    },
  });

  // Cost/sec (changed from Cost Change - increase shows absolute increase, not percentage)
  panels.push({
    id: createPanelId('costs'),
    title: 'Cost/sec',
    type: 'stat',
    gridPos: gridPos(4, 0, 4, 6),
    queries: [createQuery(METRICS.COST_MICRO_CENTS_TOTAL, 'rate', { legend: 'Cost/sec' })],
    options: {
      type: 'stat',
      options: { colorMode: 'value', graphMode: 'area', textMode: 'auto', unit: '$/s', decimals: 4 },
    },
  });

  // Input Tokens (replaced Avg Daily Cost - avg on counter doesn't give daily average)
  panels.push({
    id: createPanelId('costs'),
    title: 'Input Tokens',
    type: 'stat',
    gridPos: gridPos(8, 0, 4, 6),
    queries: [createQuery(METRICS.TOKENS_TOTAL, 'sum', { filters: { [LABELS.TOKEN_TYPE]: 'input' }, legend: 'Input' })],
    options: {
      type: 'stat',
      options: { colorMode: 'none', graphMode: 'area', textMode: 'auto', decimals: 0 },
    },
  });

  // Output Tokens (replaced Avg Cost/Request - same query as above was duplicate)
  panels.push({
    id: createPanelId('costs'),
    title: 'Output Tokens',
    type: 'stat',
    gridPos: gridPos(12, 0, 4, 6),
    queries: [createQuery(METRICS.TOKENS_TOTAL, 'sum', { filters: { [LABELS.TOKEN_TYPE]: 'output' }, legend: 'Output' })],
    options: {
      type: 'stat',
      options: { colorMode: 'none', graphMode: 'area', textMode: 'auto', decimals: 0 },
    },
  });

  panels.push({
    id: createPanelId('costs'),
    title: 'Total Tokens',
    type: 'stat',
    gridPos: gridPos(16, 0, 4, 6),
    queries: [createQuery(METRICS.TOKENS_TOTAL, 'sum', { legend: 'Tokens' })],
    options: {
      type: 'stat',
      options: { colorMode: 'none', graphMode: 'area', textMode: 'auto', decimals: 0 },
    },
  });

  // Total Requests (replaced Avg $/1K Tokens - needs complex calculation not supported)
  panels.push({
    id: createPanelId('costs'),
    title: 'Total Requests',
    type: 'stat',
    gridPos: gridPos(20, 0, 4, 6),
    queries: [createQuery(METRICS.REQUESTS_TOTAL, 'sum', { legend: 'Requests' })],
    options: {
      type: 'stat',
      options: { colorMode: 'none', graphMode: 'area', textMode: 'auto', decimals: 0 },
    },
  });

  // Row 2: Cost Trends (h=10)
  panels.push({
    id: createPanelId('costs'),
    title: 'Total Cost Trend',
    type: 'timeseries',
    gridPos: gridPos(0, 6, 12, 10),
    queries: [createQuery(METRICS.COST_MICRO_CENTS_TOTAL, 'rate', { legend: 'Cost' })],
    options: {
      type: 'timeseries',
      options: {
        style: 'area',
        showLegend: false,
        stacked: false,
        fill: 0.3,
        lineWidth: 2,
        pointSize: 0,
        yAxisLabel: 'Cost/s',
        yAxisUnit: '$',
      },
    },
  });

  panels.push({
    id: createPanelId('costs'),
    title: 'Cost by Provider',
    type: 'timeseries',
    gridPos: gridPos(12, 6, 12, 10),
    queries: [
      createQuery(METRICS.COST_MICRO_CENTS_TOTAL, 'rate', {
        groupBy: [LABELS.PROVIDER],
        legend: '{{provider}}',
      }),
    ],
    options: {
      type: 'timeseries',
      options: {
        style: 'area',
        showLegend: true,
        legendPosition: 'bottom',
        stacked: true,
        fill: 0.3,
        lineWidth: 2,
        pointSize: 0,
        yAxisLabel: 'Cost/s',
        yAxisUnit: '$',
      },
    },
  });

  // Row 3: Token Analysis (h=10)
  panels.push({
    id: createPanelId('costs'),
    title: 'Token Consumption by Model',
    type: 'timeseries',
    gridPos: gridPos(0, 16, 12, 10),
    queries: [
      createQuery(METRICS.TOKENS_TOTAL, 'rate', {
        groupBy: [LABELS.MODEL],
        legend: '{{model}}',
      }),
    ],
    options: {
      type: 'timeseries',
      options: {
        style: 'area',
        showLegend: true,
        legendPosition: 'bottom',
        stacked: true,
        fill: 0.3,
        lineWidth: 2,
        pointSize: 0,
        yAxisLabel: 'Tokens/s',
      },
    },
  });

  panels.push({
    id: createPanelId('costs'),
    title: 'Input vs Output Tokens',
    type: 'timeseries',
    gridPos: gridPos(12, 16, 12, 10),
    queries: [
      createQuery(METRICS.TOKENS_TOTAL, 'rate', {
        filters: { [LABELS.TOKEN_TYPE]: 'input' },
        legend: 'Input',
        color: '#2196f3',
      }),
      createQuery(METRICS.TOKENS_TOTAL, 'rate', {
        filters: { [LABELS.TOKEN_TYPE]: 'output' },
        legend: 'Output',
        color: '#4caf50',
      }),
    ],
    options: {
      type: 'timeseries',
      options: {
        style: 'area',
        showLegend: true,
        legendPosition: 'bottom',
        stacked: true,
        fill: 0.3,
        lineWidth: 2,
        pointSize: 0,
        yAxisLabel: 'Tokens/s',
      },
    },
  });

  // Row 4: Cost Attribution (h=10)
  panels.push({
    id: createPanelId('costs'),
    title: 'Cost by Route',
    type: 'pie',
    gridPos: gridPos(0, 26, 8, 10),
    queries: [
      createQuery(METRICS.COST_MICRO_CENTS_TOTAL, 'sum', {
        groupBy: [LABELS.ROUTE_ID],
        legend: '{{route_id}}',
      }),
    ],
    options: {
      type: 'pie',
      options: { showLegend: true, legendPosition: 'right', showLabels: true, donut: true },
    },
  });

  panels.push({
    id: createPanelId('costs'),
    title: 'Cost Details',
    type: 'table',
    gridPos: gridPos(8, 26, 16, 10),
    queries: [
      createQuery(METRICS.COST_MICRO_CENTS_TOTAL, 'sum', {
        groupBy: [LABELS.ROUTE_ID, LABELS.PROVIDER, LABELS.MODEL],
      }),
    ],
    options: { type: 'table', options: { showLegend: false } },
  });

  // Row 5: Cache Savings - Cost optimization visibility (h=10)
  panels.push({
    id: createPanelId('costs'),
    title: 'Cache Tokens Saved',
    type: 'stat',
    gridPos: gridPos(0, 36, 6, 6),
    queries: [createQuery(METRICS.CACHE_TOKENS_SAVED_TOTAL, 'sum', { legend: 'Tokens Saved' })],
    options: {
      type: 'stat',
      options: {
        colorMode: 'value',
        graphMode: 'area',
        textMode: 'auto',
        decimals: 0,
        thresholds: [
          { value: 0, color: '#9e9e9e' },
          { value: 1000, color: '#4caf50' },
        ],
      },
    },
  });

  panels.push({
    id: createPanelId('costs'),
    title: 'Cache Cost Saved',
    type: 'stat',
    gridPos: gridPos(6, 36, 6, 6),
    queries: [createQuery(METRICS.CACHE_COST_SAVED_MICRO_CENTS_TOTAL, 'sum', { legend: 'Cost Saved' })],
    options: {
      type: 'stat',
      options: {
        colorMode: 'value',
        graphMode: 'area',
        textMode: 'auto',
        unit: '$',
        decimals: 2,
        thresholds: [
          { value: 0, color: '#9e9e9e' },
          { value: 1, color: '#4caf50' },
        ],
      },
    },
  });

  panels.push({
    id: createPanelId('costs'),
    title: 'Cache Operations',
    type: 'timeseries',
    gridPos: gridPos(12, 36, 12, 10),
    queries: [
      createQuery(METRICS.CACHE_OPERATIONS_TOTAL, 'rate', {
        groupBy: ['operation'],
        legend: '{{operation}}',
      }),
    ],
    options: {
      type: 'timeseries',
      options: {
        style: 'area',
        showLegend: true,
        legendPosition: 'bottom',
        stacked: true,
        fill: 0.3,
        lineWidth: 2,
        pointSize: 0,
        yAxisLabel: 'Operations/s',
      },
    },
  });

  panels.push({
    id: createPanelId('costs'),
    title: 'Cache Savings Trend',
    type: 'timeseries',
    gridPos: gridPos(0, 46, 12, 10),
    queries: [
      createQuery(METRICS.CACHE_TOKENS_SAVED_TOTAL, 'rate', { legend: 'Tokens Saved', color: '#2196f3' }),
      createQuery(METRICS.CACHE_COST_SAVED_MICRO_CENTS_TOTAL, 'rate', { legend: 'Cost Saved ($)', color: '#4caf50' }),
    ],
    options: {
      type: 'timeseries',
      options: {
        style: 'area',
        showLegend: true,
        legendPosition: 'bottom',
        stacked: false,
        fill: 0.3,
        lineWidth: 2,
        pointSize: 0,
        yAxisLabel: 'Savings/s',
      },
    },
  });

  // Row 6: Budget Management - Financial controls (h=10)
  panels.push({
    id: createPanelId('costs'),
    title: 'Budget Usage',
    type: 'timeseries',
    gridPos: gridPos(12, 46, 12, 10),
    queries: [
      createQuery(METRICS.BUDGET_USED_GAUGE, 'avg', {
        groupBy: ['budget_type'],
        legend: '{{budget_type}} Used',
      }),
      createQuery(METRICS.BUDGET_LIMIT_GAUGE, 'avg', {
        groupBy: ['budget_type'],
        legend: '{{budget_type}} Limit',
      }),
    ],
    options: {
      type: 'timeseries',
      options: {
        style: 'line',
        showLegend: true,
        legendPosition: 'bottom',
        stacked: false,
        fill: 0.1,
        lineWidth: 2,
        pointSize: 0,
        yAxisLabel: 'Budget',
        yAxisUnit: '$',
      },
    },
  });

  return panels;
}

// ==================== Security Dashboard (14 Panels → moved Fallback/Retry/Concurrency to Reliability) ====================

function createSecurityPanels(): Panel[] {
  resetCounters();
  const panels: Panel[] = [];

  // Row 1: Security KPIs (h=6)
  panels.push({
    id: createPanelId('security'),
    title: 'Total Errors',
    type: 'stat',
    gridPos: gridPos(0, 0, 4, 6),
    queries: [createQuery(METRICS.REQUESTS_TOTAL, 'sum', { filters: { [LABELS.STATUS]: 'error' }, legend: 'Errors' })],
    options: {
      type: 'stat',
      options: {
        colorMode: 'value',
        graphMode: 'area',
        textMode: 'auto',
        decimals: 0,
        thresholds: [
          { value: 0, color: '#4caf50' },
          { value: 10, color: '#ff9800' },
          { value: 100, color: '#f44336' },
        ],
      },
    },
  });

  // Error Rate per second (changed from gauge with avg - now shows error rate trend)
  panels.push({
    id: createPanelId('security'),
    title: 'Errors/sec',
    type: 'stat',
    gridPos: gridPos(4, 0, 4, 6),
    queries: [createQuery(METRICS.REQUESTS_TOTAL, 'rate', { filters: { [LABELS.STATUS]: 'error' }, legend: 'Errors/sec' })],
    options: {
      type: 'stat',
      options: {
        colorMode: 'value',
        graphMode: 'area',
        textMode: 'auto',
        decimals: 2,
        thresholds: [
          { value: 0, color: '#4caf50' },
          { value: 0.1, color: '#ff9800' },
          { value: 1, color: '#f44336' },
        ],
      },
    },
  });

  panels.push({
    id: createPanelId('security'),
    title: 'Auth Failures',
    type: 'stat',
    gridPos: gridPos(8, 0, 4, 6),
    queries: [createQuery(METRICS.REQUESTS_TOTAL, 'sum', { filters: { [LABELS.ERROR_TYPE]: 'auth' }, legend: 'Auth Failures' })],
    options: {
      type: 'stat',
      options: { colorMode: 'value', graphMode: 'area', textMode: 'auto', decimals: 0 },
    },
  });

  panels.push({
    id: createPanelId('security'),
    title: 'Quota Exceeded',
    type: 'stat',
    gridPos: gridPos(12, 0, 4, 6),
    queries: [createQuery(METRICS.QUOTA_EXCEEDED_TOTAL, 'sum', { legend: 'Exceeded' })],
    options: {
      type: 'stat',
      options: { colorMode: 'value', graphMode: 'area', textMode: 'auto', decimals: 0 },
    },
  });

  panels.push({
    id: createPanelId('security'),
    title: 'Content Blocked',
    type: 'stat',
    gridPos: gridPos(16, 0, 4, 6),
    queries: [createQuery(METRICS.GUARDRAILS_TOTAL, 'sum', { filters: { status: 'blocked' }, legend: 'Blocked' })],
    options: {
      type: 'stat',
      options: { colorMode: 'value', graphMode: 'area', textMode: 'auto', decimals: 0 },
    },
  });

  panels.push({
    id: createPanelId('security'),
    title: 'Injection Detected',
    type: 'stat',
    gridPos: gridPos(20, 0, 4, 6),
    queries: [createQuery(METRICS.GUARDRAILS_TOTAL, 'sum', { filters: { guard_type: 'injection' }, legend: 'Injections' })],
    options: {
      type: 'stat',
      options: { colorMode: 'value', graphMode: 'area', textMode: 'auto', decimals: 0 },
    },
  });

  // Row 2: Error Trends (h=10)
  panels.push({
    id: createPanelId('security'),
    title: 'Error Count Trend',
    type: 'timeseries',
    gridPos: gridPos(0, 6, 12, 10),
    queries: [
      createQuery(METRICS.REQUESTS_TOTAL, 'rate', {
        filters: { [LABELS.STATUS]: 'error' },
        legend: 'Errors',
        color: '#f44336',
      }),
    ],
    options: {
      type: 'timeseries',
      options: {
        style: 'area',
        showLegend: false,
        stacked: false,
        fill: 0.3,
        lineWidth: 2,
        pointSize: 0,
        yAxisLabel: 'Errors/s',
      },
    },
  });

  panels.push({
    id: createPanelId('security'),
    title: 'Errors by Type',
    type: 'timeseries',
    gridPos: gridPos(12, 6, 12, 10),
    queries: [
      createQuery(METRICS.REQUESTS_TOTAL, 'rate', {
        filters: { [LABELS.STATUS]: 'error' },
        groupBy: [LABELS.ERROR_TYPE],
        legend: '{{error_type}}',
      }),
    ],
    options: {
      type: 'timeseries',
      options: {
        style: 'area',
        showLegend: true,
        legendPosition: 'bottom',
        stacked: true,
        fill: 0.3,
        lineWidth: 2,
        pointSize: 0,
        yAxisLabel: 'Errors/s',
      },
    },
  });

  // Row 3: Security Events (h=10)
  panels.push({
    id: createPanelId('security'),
    title: 'Auth Failure Trend',
    type: 'timeseries',
    gridPos: gridPos(0, 16, 12, 10),
    queries: [
      createQuery(METRICS.REQUESTS_TOTAL, 'rate', {
        filters: { [LABELS.ERROR_TYPE]: 'auth' },
        legend: 'Auth Failures',
        color: '#ff9800',
      }),
    ],
    options: {
      type: 'timeseries',
      options: {
        style: 'area',
        showLegend: false,
        stacked: false,
        fill: 0.3,
        lineWidth: 2,
        pointSize: 0,
        yAxisLabel: 'Failures/s',
      },
    },
  });

  panels.push({
    id: createPanelId('security'),
    title: 'Guardrails Activity',
    type: 'timeseries',
    gridPos: gridPos(12, 16, 12, 10),
    queries: [
      createQuery(METRICS.GUARDRAILS_TOTAL, 'rate', {
        groupBy: ['guard_type'],
        legend: '{{guard_type}}',
      }),
    ],
    options: {
      type: 'timeseries',
      options: {
        style: 'area',
        showLegend: true,
        legendPosition: 'bottom',
        stacked: true,
        fill: 0.3,
        lineWidth: 2,
        pointSize: 0,
        yAxisLabel: 'Events/s',
      },
    },
  });

  // Row 4: Quota & Rate Limiting (h=10)
  panels.push({
    id: createPanelId('security'),
    title: 'Quota Usage Trend',
    type: 'timeseries',
    gridPos: gridPos(0, 26, 12, 10),
    queries: [
      createQuery(METRICS.QUOTA_REMAINING_GAUGE, 'avg', {
        groupBy: ['quota_type'],
        legend: '{{quota_type}}',
      }),
    ],
    options: {
      type: 'timeseries',
      options: {
        style: 'line',
        showLegend: true,
        legendPosition: 'bottom',
        stacked: false,
        fill: 0.1,
        lineWidth: 2,
        pointSize: 0,
        yAxisLabel: 'Remaining',
      },
    },
  });

  panels.push({
    id: createPanelId('security'),
    title: 'Rate Limit Events',
    type: 'timeseries',
    gridPos: gridPos(12, 26, 12, 10),
    queries: [
      createQuery(METRICS.QUOTA_EXCEEDED_TOTAL, 'rate', {
        legend: 'Rate Limited',
        color: '#ff9800',
      }),
    ],
    options: {
      type: 'timeseries',
      options: {
        style: 'area',
        showLegend: false,
        stacked: false,
        fill: 0.3,
        lineWidth: 2,
        pointSize: 0,
        yAxisLabel: 'Events/s',
      },
    },
  });

  // Row 5: Distribution + Details (h=10)
  panels.push({
    id: createPanelId('security'),
    title: 'Error Type Distribution',
    type: 'pie',
    gridPos: gridPos(0, 36, 8, 10),
    queries: [
      createQuery(METRICS.REQUESTS_TOTAL, 'sum', {
        filters: { [LABELS.STATUS]: 'error' },
        groupBy: [LABELS.ERROR_TYPE],
        legend: '{{error_type}}',
      }),
    ],
    options: {
      type: 'pie',
      options: { showLegend: true, legendPosition: 'right', showLabels: true, donut: true },
    },
  });

  panels.push({
    id: createPanelId('security'),
    title: 'Error Details',
    type: 'table',
    gridPos: gridPos(8, 36, 16, 10),
    queries: [
      createQuery(METRICS.REQUESTS_TOTAL, 'sum', {
        filters: { [LABELS.STATUS]: 'error' },
        groupBy: [LABELS.ROUTE_ID, LABELS.ERROR_TYPE, LABELS.PROVIDER],
      }),
    ],
    options: { type: 'table', options: { showLegend: false } },
  });

  return panels;
}

// ==================== Reliability Dashboard (9 Panels) ====================

function createReliabilityPanels(): Panel[] {
  resetCounters();
  const panels: Panel[] = [];

  // Row 1: Provider Health KPIs (h=6)
  panels.push({
    id: createPanelId('reliability'),
    title: 'Provider Health',
    type: 'timeseries',
    gridPos: gridPos(0, 0, 12, 10),
    queries: [
      createQuery(METRICS.PROVIDER_UP_GAUGE, 'avg', {
        groupBy: [LABELS.PROVIDER],
        legend: '{{provider}}',
      }),
    ],
    options: {
      type: 'timeseries',
      options: {
        style: 'line',
        showLegend: true,
        legendPosition: 'bottom',
        stacked: false,
        fill: 0.1,
        lineWidth: 2,
        pointSize: 0,
        yAxisLabel: 'Health (1=Up)',
      },
    },
  });

  panels.push({
    id: createPanelId('reliability'),
    title: 'Active Requests',
    type: 'timeseries',
    gridPos: gridPos(12, 0, 12, 10),
    queries: [
      createQuery(METRICS.ACTIVE_REQUESTS_GAUGE, 'avg', {
        groupBy: [LABELS.PROVIDER],
        legend: '{{provider}}',
      }),
    ],
    options: {
      type: 'timeseries',
      options: {
        style: 'area',
        showLegend: true,
        legendPosition: 'bottom',
        stacked: true,
        fill: 0.3,
        lineWidth: 2,
        pointSize: 0,
        yAxisLabel: 'Active Requests',
      },
    },
  });

  // Row 2: Rate Limits & Connections (h=10)
  panels.push({
    id: createPanelId('reliability'),
    title: 'Provider Rate Limits',
    type: 'timeseries',
    gridPos: gridPos(0, 10, 12, 10),
    queries: [
      createQuery(METRICS.PROVIDER_RATE_LIMIT_REMAINING_GAUGE, 'avg', {
        groupBy: [LABELS.PROVIDER],
        legend: '{{provider}}',
      }),
    ],
    options: {
      type: 'timeseries',
      options: {
        style: 'line',
        showLegend: true,
        legendPosition: 'bottom',
        stacked: false,
        fill: 0.1,
        lineWidth: 2,
        pointSize: 0,
        yAxisLabel: 'Remaining',
      },
    },
  });

  panels.push({
    id: createPanelId('reliability'),
    title: 'Concurrent Connections',
    type: 'timeseries',
    gridPos: gridPos(12, 10, 12, 10),
    queries: [
      createQuery(METRICS.ACTIVE_CONNECTIONS_GAUGE, 'avg', {
        groupBy: [LABELS.PROVIDER],
        legend: '{{provider}}',
      }),
    ],
    options: {
      type: 'timeseries',
      options: {
        style: 'area',
        showLegend: true,
        legendPosition: 'bottom',
        stacked: true,
        fill: 0.3,
        lineWidth: 2,
        pointSize: 0,
        yAxisLabel: 'Connections',
      },
    },
  });

  // Row 3: Fallback & Retry Stats (h=6)
  panels.push({
    id: createPanelId('reliability'),
    title: 'Fallbacks',
    type: 'stat',
    gridPos: gridPos(0, 20, 6, 6),
    queries: [createQuery(METRICS.FALLBACKS_TOTAL, 'sum', { legend: 'Fallbacks' })],
    options: {
      type: 'stat',
      options: {
        colorMode: 'value',
        graphMode: 'area',
        textMode: 'auto',
        decimals: 0,
        thresholds: [
          { value: 0, color: '#4caf50' },
          { value: 10, color: '#ff9800' },
          { value: 50, color: '#f44336' },
        ],
      },
    },
  });

  panels.push({
    id: createPanelId('reliability'),
    title: 'Retries',
    type: 'stat',
    gridPos: gridPos(6, 20, 6, 6),
    queries: [createQuery(METRICS.RETRIES_TOTAL, 'sum', { legend: 'Retries' })],
    options: {
      type: 'stat',
      options: {
        colorMode: 'value',
        graphMode: 'area',
        textMode: 'auto',
        decimals: 0,
        thresholds: [
          { value: 0, color: '#4caf50' },
          { value: 20, color: '#ff9800' },
          { value: 100, color: '#f44336' },
        ],
      },
    },
  });

  panels.push({
    id: createPanelId('reliability'),
    title: 'Concurrency Queue',
    type: 'stat',
    gridPos: gridPos(12, 20, 6, 6),
    queries: [createQuery(METRICS.CONCURRENCY_QUEUE_SIZE_GAUGE, 'avg', { legend: 'Queue Size' })],
    options: {
      type: 'stat',
      options: {
        colorMode: 'value',
        graphMode: 'area',
        textMode: 'auto',
        decimals: 0,
        thresholds: [
          { value: 0, color: '#4caf50' },
          { value: 50, color: '#ff9800' },
          { value: 200, color: '#f44336' },
        ],
      },
    },
  });

  // Row 4: Fallback & Retry Trends (h=10)
  panels.push({
    id: createPanelId('reliability'),
    title: 'Fallback Trend',
    type: 'timeseries',
    gridPos: gridPos(0, 26, 12, 10),
    queries: [
      createQuery(METRICS.FALLBACKS_TOTAL, 'rate', {
        groupBy: ['reason'],
        legend: '{{reason}}',
      }),
    ],
    options: {
      type: 'timeseries',
      options: {
        style: 'area',
        showLegend: true,
        legendPosition: 'bottom',
        stacked: true,
        fill: 0.3,
        lineWidth: 2,
        pointSize: 0,
        yAxisLabel: 'Fallbacks/s',
      },
    },
  });

  panels.push({
    id: createPanelId('reliability'),
    title: 'Retry Trend',
    type: 'timeseries',
    gridPos: gridPos(12, 26, 12, 10),
    queries: [
      createQuery(METRICS.RETRIES_TOTAL, 'rate', {
        groupBy: ['reason'],
        legend: '{{reason}}',
      }),
    ],
    options: {
      type: 'timeseries',
      options: {
        style: 'area',
        showLegend: true,
        legendPosition: 'bottom',
        stacked: true,
        fill: 0.3,
        lineWidth: 2,
        pointSize: 0,
        yAxisLabel: 'Retries/s',
      },
    },
  });

  return panels;
}

// ==================== End Users Dashboard ====================

function createEndUsersPanels(): Panel[] {
  resetCounters();
  const panels: Panel[] = [];

  // Row 1: Top Users by Request Count (table, full width)
  panels.push({
    id: createPanelId('endusers'),
    title: 'Top Users by Requests',
    type: 'table',
    gridPos: gridPos(0, 0, 12, 10),
    queries: [
      createQuery(METRICS.REQUESTS_TOTAL, 'sum', {
        groupBy: [LABELS.END_USER],
        legend: 'Requests',
      }),
    ],
    options: { type: 'table', options: { showLegend: false } },
  });

  // Row 2: Top Users by Token Usage
  panels.push({
    id: createPanelId('endusers'),
    title: 'Top Users by Token Usage',
    type: 'table',
    gridPos: gridPos(0, 10, 6, 10),
    queries: [
      createQuery(METRICS.TOKENS_TOTAL, 'sum', {
        groupBy: [LABELS.END_USER],
        legend: 'Tokens',
      }),
    ],
    options: { type: 'table', options: { showLegend: false } },
  });

  // Top Users by Cost
  panels.push({
    id: createPanelId('endusers'),
    title: 'Top Users by Cost',
    type: 'table',
    gridPos: gridPos(6, 10, 6, 10),
    queries: [
      createQuery(METRICS.COST_MICRO_CENTS_TOTAL, 'sum', {
        groupBy: [LABELS.END_USER],
        legend: 'Cost (micro-cents)',
      }),
    ],
    options: { type: 'table', options: { showLegend: false } },
  });

  // Row 3: Requests Over Time by User (time series)
  panels.push({
    id: createPanelId('endusers'),
    title: 'Requests Over Time by User',
    type: 'timeseries',
    gridPos: gridPos(0, 20, 12, 10),
    queries: [
      createQuery(METRICS.REQUESTS_TOTAL, 'rate', {
        groupBy: [LABELS.END_USER],
        legend: '{{end_user}}',
      }),
    ],
    options: {
      type: 'timeseries',
      options: {
        style: 'line',
        showLegend: true,
        legendPosition: 'bottom',
        stacked: false,
        fill: 0.1,
        lineWidth: 2,
        pointSize: 0,
        yAxisLabel: 'Requests/s',
      },
    },
  });

  // Row 4: Latency by User
  panels.push({
    id: createPanelId('endusers'),
    title: 'P95 Latency by User',
    type: 'timeseries',
    gridPos: gridPos(0, 30, 6, 10),
    queries: [
      createQuery(METRICS.REQUEST_DURATION_SECONDS, 'p95', {
        groupBy: [LABELS.END_USER],
        legend: '{{end_user}}',
      }),
    ],
    options: {
      type: 'timeseries',
      options: {
        style: 'line',
        showLegend: true,
        legendPosition: 'bottom',
        stacked: false,
        fill: 0,
        lineWidth: 2,
        pointSize: 0,
        yAxisLabel: 'Latency (s)',
        yAxisUnit: 's',
      },
    },
  });

  // Tokens Over Time by User
  panels.push({
    id: createPanelId('endusers'),
    title: 'Token Usage Over Time by User',
    type: 'timeseries',
    gridPos: gridPos(6, 30, 6, 10),
    queries: [
      createQuery(METRICS.TOKENS_TOTAL, 'rate', {
        groupBy: [LABELS.END_USER],
        legend: '{{end_user}}',
      }),
    ],
    options: {
      type: 'timeseries',
      options: {
        style: 'area',
        showLegend: true,
        legendPosition: 'bottom',
        stacked: false,
        fill: 0.2,
        lineWidth: 2,
        pointSize: 0,
        yAxisLabel: 'Tokens/s',
      },
    },
  });

  return panels;
}

// ==================== Dashboard Configuration ====================

/**
 * All built-in dashboard configurations
 */
export const BUILTIN_DASHBOARDS: Record<BuiltInDashboardId, BuiltInDashboardConfig> = {
  overview: {
    id: 'overview',
    titleKey: 'metrics.overview',
    descriptionKey: 'metrics.overviewDescription',
    panels: createOverviewPanels(),
  },
  traffic: {
    id: 'traffic',
    titleKey: 'metrics.traffic',
    descriptionKey: 'metrics.trafficDescription',
    panels: createTrafficPanels(),
  },
  performance: {
    id: 'performance',
    titleKey: 'metrics.performance',
    descriptionKey: 'metrics.performanceDescription',
    panels: createPerformancePanels(),
  },
  costs: {
    id: 'costs',
    titleKey: 'metrics.costs',
    descriptionKey: 'metrics.costsDescription',
    panels: createCostsPanels(),
  },
  security: {
    id: 'security',
    titleKey: 'metrics.security',
    descriptionKey: 'metrics.securityDescription',
    panels: createSecurityPanels(),
  },
  reliability: {
    id: 'reliability',
    titleKey: 'metrics.reliability',
    descriptionKey: 'metrics.reliabilityDescription',
    panels: createReliabilityPanels(),
  },
  'end-users': {
    id: 'end-users',
    titleKey: 'metrics.endUsers',
    descriptionKey: 'metrics.endUsersDescription',
    panels: createEndUsersPanels(),
  },
};

/**
 * Get panels for a specific built-in dashboard
 */
export function getBuiltInPanels(dashboardId: BuiltInDashboardId): Panel[] {
  return BUILTIN_DASHBOARDS[dashboardId]?.panels ?? [];
}

/**
 * Get all built-in dashboard IDs
 */
export function getBuiltInDashboardIds(): BuiltInDashboardId[] {
  return Object.keys(BUILTIN_DASHBOARDS) as BuiltInDashboardId[];
}

/**
 * Clone a panel with new IDs (for copying to custom dashboards)
 */
export function clonePanel(panel: Panel): Panel {
  const newId = `cloned_${Date.now().toString(36)}${Math.random().toString(36).slice(2, 9)}`;

  return {
    ...panel,
    id: newId,
    queries: panel.queries?.map((q) => ({
      ...q,
      id: `cloned_qy_${Date.now().toString(36)}${Math.random().toString(36).slice(2, 9)}`,
    })),
  };
}

/**
 * Clone all panels from a built-in dashboard (for cloning entire dashboard)
 */
export function cloneBuiltInDashboardPanels(dashboardId: BuiltInDashboardId): Panel[] {
  const panels = getBuiltInPanels(dashboardId);
  return panels.map(clonePanel);
}
