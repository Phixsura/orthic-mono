# Metrics Dashboard - Tremor React 实现方案

基于 [Tremor React](https://tremor.so/) 组件库的统一指标展示方案。

---

## 一、技术栈

```json
{
  "dependencies": {
    "@tremor/react": "^3.18.0",
    "tailwindcss": "^4.0.0",
    "react": "^18.2.0",
    "@tanstack/react-query": "^5.0.0"
  }
}
```

---

## 二、Tremor 组件与指标映射

### 2.1 组件选型

| 场景 | Tremor 组件 | 用途 |
|------|-------------|------|
| 单值指标 | `Card` + 自定义 | Total Requests, Cost, etc. |
| 时序趋势 | `AreaChart` / `LineChart` | QPS, Token 趋势 |
| 分布对比 | `BarChart` (horizontal) | Cost by Provider |
| 占比分析 | `DonutChart` | Request Distribution |
| 迷你趋势 | `SparkChart` | 卡片内 sparkline |
| 进度/配额 | `ProgressBar` / `ProgressCircle` | Quota Usage |
| 状态追踪 | `Tracker` | SLA / Uptime |
| 数据表格 | `Table` | Detailed Metrics |
| 分类统计 | `BarList` | Top Error Routes |

### 2.2 组件属性速查

```typescript
// AreaChart / LineChart
<AreaChart
  data={data}
  index="time"                    // X 轴字段
  categories={["openai", "anthropic"]}  // Y 轴系列
  colors={["emerald", "violet"]}
  valueFormatter={(v) => `${v} req/s`}
  showLegend={true}
  showGridLines={true}
  showAnimation={true}
/>

// BarChart
<BarChart
  data={data}
  index="name"
  categories={["cost"]}
  layout="vertical"               // 横向柱状图
  valueFormatter={(v) => `$${v.toFixed(2)}`}
/>

// DonutChart
<DonutChart
  data={data}
  index="name"
  category="value"
  colors={["blue", "cyan", "indigo"]}
  variant="pie"                   // "pie" | "donut"
/>

// SparkChart
<SparkChart
  data={data}
  categories={["value"]}
  index="date"
  colors={["emerald"]}
/>

// BarList
<BarList
  data={data}
  valueFormatter={(v) => `${v} errors`}
/>

// Tracker
<Tracker
  data={data}                     // { color, tooltip }[]
/>
```

---

## 三、统一数据 Hook

### 3.1 核心 Hook

```typescript
// src/hooks/useMetrics.ts
import { useQuery } from '@tanstack/react-query';
import { metricsApi, MetricsQuery, MetricsResponse } from '@/api/metrics';

export function useMetrics(query: MetricsQuery, options?: { enabled?: boolean }) {
  return useQuery({
    queryKey: ['metrics', query],
    queryFn: () => metricsApi.query(query),
    staleTime: 60_000, // 1 分钟缓存
    ...options,
  });
}

// 便捷 Hook: 获取单个聚合值
export function useMetricValue(
  metric: string,
  aggregation: string,
  filters?: Record<string, string>,
  timeRange?: TimeRange
): number | null {
  const { data } = useMetrics({
    metric,
    aggregation,
    filters,
    time_range: timeRange || getDefaultTimeRange(),
  });
  return data?.result?.[0]?.value ?? null;
}

// 便捷 Hook: 获取时序数据 (用于图表)
export function useMetricSeries(
  metric: string,
  aggregation: string,
  groupBy?: string[],
  step?: string,
  timeRange?: TimeRange
) {
  const { data, isLoading } = useMetrics({
    metric,
    aggregation,
    group_by: groupBy,
    step: step || '1h',
    time_range: timeRange || getDefaultTimeRange(),
  });

  // 转换为 Tremor 图表格式
  const chartData = useMemo(() => {
    if (!data?.series) return [];
    return transformToTremorFormat(data.series, groupBy);
  }, [data, groupBy]);

  return { data: chartData, isLoading };
}

// 便捷 Hook: 获取分组聚合数据 (用于饼图、柱状图)
export function useMetricBreakdown(
  metric: string,
  aggregation: string,
  groupBy: string,
  timeRange?: TimeRange
) {
  const { data, isLoading } = useMetrics({
    metric,
    aggregation,
    group_by: [groupBy],
    time_range: timeRange || getDefaultTimeRange(),
  });

  const breakdownData = useMemo(() => {
    if (!data?.result) return [];
    return data.result.map(r => ({
      name: r.labels[groupBy] || 'unknown',
      value: r.value,
    }));
  }, [data, groupBy]);

  return { data: breakdownData, isLoading };
}
```

### 3.2 数据格式转换

```typescript
// src/lib/metrics-transform.ts

// 转换为 Tremor 时序图表格式
// Input:  [{ labels: { provider: "openai" }, values: [[ts, val], ...] }, ...]
// Output: [{ time: "10:00", openai: 12.5, anthropic: 8.3 }, ...]
export function transformToTremorFormat(
  series: MetricSeries[],
  groupBy?: string[]
): Record<string, string | number>[] {
  if (!series.length) return [];

  const timeMap = new Map<number, Record<string, string | number>>();
  const dimension = groupBy?.[0] || 'value';

  series.forEach(s => {
    const label = s.labels[dimension] || 'total';
    s.values.forEach(([ts, val]) => {
      const existing = timeMap.get(ts) || {
        time: formatTime(ts),
        timestamp: ts,
      };
      existing[label] = val;
      timeMap.set(ts, existing);
    });
  });

  return Array.from(timeMap.values()).sort((a, b) =>
    (a.timestamp as number) - (b.timestamp as number)
  );
}

// 格式化函数
export const formatters = {
  number: (v: number) => v.toLocaleString(),
  percent: (v: number) => `${v.toFixed(1)}%`,
  cost: (v: number) => `$${(v / 100_000_000).toFixed(4)}`,
  latency: (v: number) => v >= 1000 ? `${(v/1000).toFixed(2)}s` : `${Math.round(v)}ms`,
  qps: (v: number) => `${v.toFixed(2)}/s`,
  tokens: (v: number) => v >= 1_000_000 ? `${(v/1_000_000).toFixed(1)}M` : `${(v/1_000).toFixed(1)}K`,
};
```

---

## 四、通用组件封装

### 4.1 MetricCard - 指标卡片

```typescript
// src/components/metrics/MetricCard.tsx
import { Card, SparkChart, Badge } from '@tremor/react';
import { useMetricValue, useMetricSeries } from '@/hooks/useMetrics';

interface MetricCardProps {
  title: string;
  metric: string;
  aggregation?: string;
  filters?: Record<string, string>;
  format?: 'number' | 'percent' | 'cost' | 'latency' | 'tokens';
  showTrend?: boolean;
  showSparkline?: boolean;
  icon?: React.ReactNode;
  color?: 'emerald' | 'red' | 'amber' | 'blue' | 'violet';
}

export function MetricCard({
  title,
  metric,
  aggregation = 'sum',
  filters,
  format = 'number',
  showTrend = false,
  showSparkline = false,
  icon,
  color = 'blue',
}: MetricCardProps) {
  const value = useMetricValue(metric, aggregation, filters);
  const { data: sparkData } = useMetricSeries(metric, aggregation, undefined, '1h');

  const formatter = formatters[format];
  const displayValue = value !== null ? formatter(value) : '—';

  // 计算环比变化
  const trend = useMemo(() => {
    if (!showTrend || sparkData.length < 2) return null;
    const current = sparkData[sparkData.length - 1]?.total || 0;
    const previous = sparkData[sparkData.length - 2]?.total || 0;
    if (previous === 0) return null;
    return ((current - previous) / previous) * 100;
  }, [sparkData, showTrend]);

  return (
    <Card className="p-4">
      <div className="flex items-center justify-between">
        <p className="text-sm font-medium text-tremor-content">{title}</p>
        {icon}
      </div>
      <div className="mt-2 flex items-baseline gap-2">
        <p className="text-2xl font-semibold text-tremor-content-strong">
          {displayValue}
        </p>
        {trend !== null && (
          <Badge color={trend >= 0 ? 'emerald' : 'red'}>
            {trend >= 0 ? '↑' : '↓'} {Math.abs(trend).toFixed(1)}%
          </Badge>
        )}
      </div>
      {showSparkline && sparkData.length > 0 && (
        <SparkChart
          data={sparkData}
          categories={['total']}
          index="time"
          colors={[color]}
          className="mt-4 h-10"
        />
      )}
    </Card>
  );
}
```

### 4.2 TimeSeriesChart - 时序图表

```typescript
// src/components/metrics/TimeSeriesChart.tsx
import { Card, AreaChart, LineChart, BarChart, Title } from '@tremor/react';
import { useMetricSeries } from '@/hooks/useMetrics';

interface TimeSeriesChartProps {
  title: string;
  metric: string;
  aggregation?: string;
  groupBy?: string[];
  chartType?: 'area' | 'line' | 'bar';
  stacked?: boolean;
  format?: keyof typeof formatters;
  colors?: string[];
  height?: string;
}

export function TimeSeriesChart({
  title,
  metric,
  aggregation = 'sum',
  groupBy,
  chartType = 'area',
  stacked = false,
  format = 'number',
  colors,
  height = 'h-72',
}: TimeSeriesChartProps) {
  const { data, isLoading } = useMetricSeries(metric, aggregation, groupBy);

  // 获取所有系列名称 (除了 time 和 timestamp)
  const categories = useMemo(() => {
    if (!data.length) return [];
    return Object.keys(data[0]).filter(k => !['time', 'timestamp'].includes(k));
  }, [data]);

  const ChartComponent = {
    area: AreaChart,
    line: LineChart,
    bar: BarChart,
  }[chartType];

  return (
    <Card>
      <Title>{title}</Title>
      <ChartComponent
        className={`mt-4 ${height}`}
        data={data}
        index="time"
        categories={categories}
        colors={colors || getDefaultColors(categories.length)}
        valueFormatter={formatters[format]}
        showLegend={categories.length > 1}
        showGridLines={true}
        showAnimation={true}
        stack={stacked}
      />
    </Card>
  );
}
```

### 4.3 BreakdownChart - 分布图表

```typescript
// src/components/metrics/BreakdownChart.tsx
import { Card, DonutChart, BarChart, BarList, Title } from '@tremor/react';
import { useMetricBreakdown } from '@/hooks/useMetrics';

interface BreakdownChartProps {
  title: string;
  metric: string;
  aggregation?: string;
  groupBy: string;
  chartType?: 'donut' | 'pie' | 'bar' | 'horizontal-bar' | 'list';
  format?: keyof typeof formatters;
  colors?: string[];
  limit?: number;
}

export function BreakdownChart({
  title,
  metric,
  aggregation = 'sum',
  groupBy,
  chartType = 'donut',
  format = 'number',
  colors,
  limit = 10,
}: BreakdownChartProps) {
  const { data, isLoading } = useMetricBreakdown(metric, aggregation, groupBy);

  const limitedData = useMemo(() => {
    const sorted = [...data].sort((a, b) => b.value - a.value);
    if (sorted.length <= limit) return sorted;
    const top = sorted.slice(0, limit - 1);
    const other = sorted.slice(limit - 1);
    const otherSum = other.reduce((sum, d) => sum + d.value, 0);
    return [...top, { name: 'Other', value: otherSum }];
  }, [data, limit]);

  if (chartType === 'list') {
    return (
      <Card>
        <Title>{title}</Title>
        <BarList
          data={limitedData}
          valueFormatter={formatters[format]}
          className="mt-4"
        />
      </Card>
    );
  }

  if (chartType === 'donut' || chartType === 'pie') {
    return (
      <Card>
        <Title>{title}</Title>
        <DonutChart
          data={limitedData}
          index="name"
          category="value"
          variant={chartType}
          valueFormatter={formatters[format]}
          colors={colors || getDefaultColors(limitedData.length)}
          className="mt-4 h-52"
        />
      </Card>
    );
  }

  // Bar chart
  return (
    <Card>
      <Title>{title}</Title>
      <BarChart
        data={limitedData}
        index="name"
        categories={['value']}
        layout={chartType === 'horizontal-bar' ? 'vertical' : 'horizontal'}
        valueFormatter={formatters[format]}
        colors={colors || ['blue']}
        className="mt-4 h-60"
      />
    </Card>
  );
}
```

### 4.4 MetricTable - 指标表格

```typescript
// src/components/metrics/MetricTable.tsx
import { Card, Table, TableHead, TableRow, TableHeaderCell, TableBody, TableCell, Badge, Title } from '@tremor/react';

interface MetricTableColumn {
  key: string;
  label: string;
  format?: keyof typeof formatters;
  badge?: { thresholds: { value: number; color: string }[] };
}

interface MetricTableProps {
  title: string;
  data: Record<string, any>[];
  columns: MetricTableColumn[];
  sortBy?: string;
  sortDirection?: 'asc' | 'desc';
}

export function MetricTable({
  title,
  data,
  columns,
  sortBy,
  sortDirection = 'desc',
}: MetricTableProps) {
  const sortedData = useMemo(() => {
    if (!sortBy) return data;
    return [...data].sort((a, b) => {
      const aVal = a[sortBy] ?? 0;
      const bVal = b[sortBy] ?? 0;
      return sortDirection === 'desc' ? bVal - aVal : aVal - bVal;
    });
  }, [data, sortBy, sortDirection]);

  return (
    <Card>
      <Title>{title}</Title>
      <Table className="mt-4">
        <TableHead>
          <TableRow>
            {columns.map(col => (
              <TableHeaderCell key={col.key}>{col.label}</TableHeaderCell>
            ))}
          </TableRow>
        </TableHead>
        <TableBody>
          {sortedData.map((row, idx) => (
            <TableRow key={idx}>
              {columns.map(col => {
                const value = row[col.key];
                const formatted = col.format ? formatters[col.format](value) : value;

                if (col.badge) {
                  const badgeColor = col.badge.thresholds.find(t => value >= t.value)?.color || 'gray';
                  return (
                    <TableCell key={col.key}>
                      <Badge color={badgeColor}>{formatted}</Badge>
                    </TableCell>
                  );
                }

                return <TableCell key={col.key}>{formatted}</TableCell>;
              })}
            </TableRow>
          ))}
        </TableBody>
      </Table>
    </Card>
  );
}
```

---

## 五、Tab 配置化实现

### 5.1 配置结构

```typescript
// src/config/metrics-tabs.ts

interface CardConfig {
  type: 'card';
  title: string;
  metric: string;
  aggregation: string;
  filters?: Record<string, string>;
  format: string;
  showSparkline?: boolean;
  showTrend?: boolean;
  color?: string;
  colSpan?: number;  // grid 列数
}

interface ChartConfig {
  type: 'timeseries' | 'breakdown';
  title: string;
  metric: string;
  aggregation: string;
  groupBy?: string[];
  chartType: string;
  format: string;
  colors?: string[];
  colSpan?: number;
}

interface TableConfig {
  type: 'table';
  title: string;
  dataSource: string;  // 引用哪个查询结果
  columns: MetricTableColumn[];
  colSpan?: number;
}

type ComponentConfig = CardConfig | ChartConfig | TableConfig;

interface TabConfig {
  id: string;
  title: string;
  components: ComponentConfig[];
  layout: 'grid-4' | 'grid-3' | 'grid-2';  // 网格列数
}
```

### 5.2 Overview Tab 配置

```typescript
export const overviewTabConfig: TabConfig = {
  id: 'overview',
  title: 'Overview',
  layout: 'grid-4',
  components: [
    // Row 1: Summary Cards
    {
      type: 'card',
      title: 'Total Requests',
      metric: 'orthic_requests_total',
      aggregation: 'sum',
      format: 'number',
      showSparkline: true,
      showTrend: true,
      color: 'blue',
    },
    {
      type: 'card',
      title: 'Success Rate',
      metric: 'orthic_requests_total',
      aggregation: 'sum',
      filters: { status: 'success' },
      format: 'percent',
      // 需要除以总请求数,用 computed 字段处理
      computed: 'success_rate',
      color: 'emerald',
    },
    {
      type: 'card',
      title: 'Total Tokens',
      metric: 'orthic_tokens_total',
      aggregation: 'sum',
      format: 'tokens',
      showSparkline: true,
    },
    {
      type: 'card',
      title: 'Total Cost',
      metric: 'orthic_cost_total',
      aggregation: 'sum',
      format: 'cost',
      showSparkline: true,
      showTrend: true,
      color: 'amber',
    },

    // Row 2: Trend Charts
    {
      type: 'timeseries',
      title: 'Request Trend',
      metric: 'orthic_requests_total',
      aggregation: 'sum',
      chartType: 'area',
      format: 'number',
      colSpan: 2,
    },
    {
      type: 'timeseries',
      title: 'Token Usage',
      metric: 'orthic_tokens_total',
      aggregation: 'sum',
      groupBy: ['direction'],
      chartType: 'area',
      format: 'tokens',
      colors: ['blue', 'violet'],
      colSpan: 2,
    },

    // Row 3: Cost & Latency
    {
      type: 'timeseries',
      title: 'Cost Trend',
      metric: 'orthic_cost_total',
      aggregation: 'sum',
      chartType: 'area',
      format: 'cost',
      colors: ['amber'],
      colSpan: 2,
    },
    {
      type: 'timeseries',
      title: 'Latency (P50/P95/P99)',
      metric: 'orthic_request_duration_seconds',
      aggregation: 'multi', // 特殊: 多个聚合
      aggregations: ['p50', 'p95', 'p99'],
      chartType: 'line',
      format: 'latency',
      colSpan: 2,
    },
  ],
};
```

### 5.3 Providers Tab 配置

```typescript
export const providersTabConfig: TabConfig = {
  id: 'providers',
  title: 'Providers',
  layout: 'grid-4',
  components: [
    // Summary Cards
    {
      type: 'card',
      title: 'Active Providers',
      metric: 'orthic_requests_total',
      aggregation: 'count_distinct',
      distinctBy: 'provider',
      format: 'number',
    },
    {
      type: 'card',
      title: 'Models Used',
      metric: 'orthic_requests_total',
      aggregation: 'count_distinct',
      distinctBy: 'model',
      format: 'number',
    },
    {
      type: 'card',
      title: 'Total Requests',
      metric: 'orthic_requests_total',
      aggregation: 'sum',
      format: 'number',
    },
    {
      type: 'card',
      title: 'Total Cost',
      metric: 'orthic_cost_total',
      aggregation: 'sum',
      format: 'cost',
    },

    // QPS by Provider
    {
      type: 'timeseries',
      title: 'QPS by Provider',
      metric: 'orthic_requests_total',
      aggregation: 'rate',
      groupBy: ['provider'],
      chartType: 'line',
      format: 'qps',
      colSpan: 2,
    },

    // SLA by Provider
    {
      type: 'timeseries',
      title: 'Success Rate by Provider',
      metric: 'orthic_requests_total',
      aggregation: 'success_rate',  // 特殊聚合
      groupBy: ['provider'],
      chartType: 'line',
      format: 'percent',
      colSpan: 2,
    },

    // Input Tokens
    {
      type: 'timeseries',
      title: 'Input Tokens by Provider',
      metric: 'orthic_tokens_total',
      aggregation: 'sum',
      filters: { direction: 'input' },
      groupBy: ['provider'],
      chartType: 'area',
      format: 'tokens',
      colSpan: 2,
    },

    // Output Tokens
    {
      type: 'timeseries',
      title: 'Output Tokens by Provider',
      metric: 'orthic_tokens_total',
      aggregation: 'sum',
      filters: { direction: 'output' },
      groupBy: ['provider'],
      chartType: 'area',
      format: 'tokens',
      colSpan: 2,
    },

    // Latency Percentiles (4 small charts)
    {
      type: 'timeseries',
      title: 'P50 Latency',
      metric: 'orthic_request_duration_seconds',
      aggregation: 'p50',
      groupBy: ['provider'],
      chartType: 'line',
      format: 'latency',
      colSpan: 1,
    },
    {
      type: 'timeseries',
      title: 'P90 Latency',
      metric: 'orthic_request_duration_seconds',
      aggregation: 'p90',
      groupBy: ['provider'],
      chartType: 'line',
      format: 'latency',
      colSpan: 1,
    },
    {
      type: 'timeseries',
      title: 'P95 Latency',
      metric: 'orthic_request_duration_seconds',
      aggregation: 'p95',
      groupBy: ['provider'],
      chartType: 'line',
      format: 'latency',
      colSpan: 1,
    },
    {
      type: 'timeseries',
      title: 'P99 Latency',
      metric: 'orthic_request_duration_seconds',
      aggregation: 'p99',
      groupBy: ['provider'],
      chartType: 'line',
      format: 'latency',
      colSpan: 1,
    },

    // Cost by Provider
    {
      type: 'breakdown',
      title: 'Cost by Provider',
      metric: 'orthic_cost_total',
      aggregation: 'sum',
      groupBy: ['provider'],
      chartType: 'horizontal-bar',
      format: 'cost',
      colSpan: 2,
    },

    // Cost by Model
    {
      type: 'breakdown',
      title: 'Cost by Model',
      metric: 'orthic_cost_total',
      aggregation: 'sum',
      groupBy: ['model'],
      chartType: 'horizontal-bar',
      format: 'cost',
      colSpan: 2,
    },
  ],
};
```

### 5.4 Errors Tab 配置

```typescript
export const errorsTabConfig: TabConfig = {
  id: 'errors',
  title: 'Errors',
  layout: 'grid-4',
  components: [
    // Summary Cards
    {
      type: 'card',
      title: 'Total Errors',
      metric: 'orthic_errors_total',
      aggregation: 'sum',
      format: 'number',
      color: 'red',
      showTrend: true,
    },
    {
      type: 'card',
      title: 'Error Rate',
      metric: 'orthic_requests_total',
      aggregation: 'error_rate',
      format: 'percent',
      color: 'red',
    },
    {
      type: 'card',
      title: '4xx Errors',
      metric: 'orthic_errors_total',
      aggregation: 'sum',
      filters: { error_type: ['rate_limit', 'auth_error', 'bad_request', 'not_found'] },
      format: 'number',
      color: 'amber',
    },
    {
      type: 'card',
      title: '5xx Errors',
      metric: 'orthic_errors_total',
      aggregation: 'sum',
      filters: { error_type: ['timeout', 'server_error', 'gateway_error'] },
      format: 'number',
      color: 'red',
    },

    // Error Trend by Type
    {
      type: 'timeseries',
      title: 'Errors by Type',
      metric: 'orthic_errors_total',
      aggregation: 'sum',
      groupBy: ['error_type'],
      chartType: 'area',
      format: 'number',
      colSpan: 2,
    },

    // Error Trend by Provider
    {
      type: 'timeseries',
      title: 'Errors by Provider',
      metric: 'orthic_errors_total',
      aggregation: 'sum',
      groupBy: ['provider'],
      chartType: 'line',
      format: 'number',
      colSpan: 2,
    },

    // Error Rate by Provider
    {
      type: 'timeseries',
      title: 'Error Rate by Provider',
      metric: 'orthic_requests_total',
      aggregation: 'error_rate',
      groupBy: ['provider'],
      chartType: 'line',
      format: 'percent',
      colSpan: 2,
    },

    // Error Distribution
    {
      type: 'breakdown',
      title: 'Error Distribution',
      metric: 'orthic_errors_total',
      aggregation: 'sum',
      groupBy: ['error_type'],
      chartType: 'donut',
      format: 'number',
      colSpan: 2,
    },

    // Top Error Routes
    {
      type: 'breakdown',
      title: 'Top Error Routes',
      metric: 'orthic_errors_total',
      aggregation: 'sum',
      groupBy: ['route_id'],
      chartType: 'list',
      format: 'number',
      limit: 5,
      colSpan: 4,
    },
  ],
};
```

### 5.5 Tab 渲染器

```typescript
// src/components/metrics/TabRenderer.tsx
import { TabConfig, ComponentConfig } from '@/config/metrics-tabs';
import { MetricCard } from './MetricCard';
import { TimeSeriesChart } from './TimeSeriesChart';
import { BreakdownChart } from './BreakdownChart';
import { MetricTable } from './MetricTable';

interface TabRendererProps {
  config: TabConfig;
  timeRange: TimeRange;
}

export function TabRenderer({ config, timeRange }: TabRendererProps) {
  const gridCols = {
    'grid-4': 'grid-cols-1 md:grid-cols-2 lg:grid-cols-4',
    'grid-3': 'grid-cols-1 md:grid-cols-3',
    'grid-2': 'grid-cols-1 md:grid-cols-2',
  }[config.layout];

  return (
    <div className={`grid gap-4 ${gridCols}`}>
      {config.components.map((comp, idx) => {
        const colSpan = comp.colSpan ? `col-span-${comp.colSpan}` : '';

        switch (comp.type) {
          case 'card':
            return (
              <div key={idx} className={colSpan}>
                <MetricCard {...comp} timeRange={timeRange} />
              </div>
            );
          case 'timeseries':
            return (
              <div key={idx} className={colSpan}>
                <TimeSeriesChart {...comp} timeRange={timeRange} />
              </div>
            );
          case 'breakdown':
            return (
              <div key={idx} className={colSpan}>
                <BreakdownChart {...comp} timeRange={timeRange} />
              </div>
            );
          case 'table':
            return (
              <div key={idx} className={colSpan}>
                <MetricTable {...comp} timeRange={timeRange} />
              </div>
            );
          default:
            return null;
        }
      })}
    </div>
  );
}
```

---

## 六、Explorer Tab 实现

### 6.1 Explorer 状态

```typescript
// src/pages/metrics/ExplorerTab.tsx
interface ExplorerState {
  metric: string;
  aggregation: string;
  groupBy: string[];
  filters: Record<string, string[]>;
  chartType: 'line' | 'area' | 'bar' | 'donut' | 'table';
  displayOptions: {
    title: string;
    showLegend: boolean;
    showGrid: boolean;
    stacked: boolean;
  };
}
```

### 6.2 Explorer UI

```typescript
export function ExplorerTab({ timeRange }: { timeRange: TimeRange }) {
  const [state, setState] = useState<ExplorerState>(defaultExplorerState);

  const { data, isLoading } = useMetrics({
    metric: state.metric,
    aggregation: state.aggregation,
    group_by: state.groupBy.length > 0 ? state.groupBy : undefined,
    filters: state.filters,
    time_range: timeRange,
    step: state.groupBy.length > 0 || state.chartType !== 'donut' ? '1h' : undefined,
  });

  return (
    <div className="space-y-6">
      {/* Query Builder */}
      <Card>
        <div className="grid grid-cols-4 gap-4">
          {/* Metric Selector */}
          <div>
            <Label>Metric</Label>
            <Select value={state.metric} onValueChange={v => setState(s => ({ ...s, metric: v }))}>
              {METRICS_CATALOG.map(m => (
                <SelectItem key={m.name} value={m.name}>{m.description}</SelectItem>
              ))}
            </Select>
          </div>

          {/* Aggregation Selector */}
          <div>
            <Label>Aggregation</Label>
            <Select value={state.aggregation} onValueChange={v => setState(s => ({ ...s, aggregation: v }))}>
              <SelectItem value="sum">Sum</SelectItem>
              <SelectItem value="avg">Average</SelectItem>
              <SelectItem value="rate">Rate (/s)</SelectItem>
              <SelectItem value="p50">P50</SelectItem>
              <SelectItem value="p90">P90</SelectItem>
              <SelectItem value="p95">P95</SelectItem>
              <SelectItem value="p99">P99</SelectItem>
            </Select>
          </div>

          {/* Group By */}
          <div>
            <Label>Group By</Label>
            <MultiSelect
              value={state.groupBy}
              onValueChange={v => setState(s => ({ ...s, groupBy: v }))}
            >
              {AVAILABLE_LABELS.map(l => (
                <MultiSelectItem key={l} value={l}>{l}</MultiSelectItem>
              ))}
            </MultiSelect>
          </div>

          {/* Chart Type */}
          <div>
            <Label>Visualization</Label>
            <Select value={state.chartType} onValueChange={v => setState(s => ({ ...s, chartType: v }))}>
              <SelectItem value="line">Line Chart</SelectItem>
              <SelectItem value="area">Area Chart</SelectItem>
              <SelectItem value="bar">Bar Chart</SelectItem>
              <SelectItem value="donut">Donut Chart</SelectItem>
              <SelectItem value="table">Table</SelectItem>
            </Select>
          </div>
        </div>

        {/* Filters */}
        <div className="mt-4">
          <Label>Filters</Label>
          <FilterBuilder
            filters={state.filters}
            onChange={f => setState(s => ({ ...s, filters: f }))}
            availableLabels={getLabelsForMetric(state.metric)}
          />
        </div>

        {/* Title Input */}
        <div className="mt-4">
          <Label>Custom Title</Label>
          <Input
            value={state.displayOptions.title}
            onChange={e => setState(s => ({
              ...s,
              displayOptions: { ...s.displayOptions, title: e.target.value }
            }))}
            placeholder="Enter custom title..."
          />
        </div>
      </Card>

      {/* Chart Preview */}
      <Card>
        <Title>{state.displayOptions.title || `${state.metric} (${state.aggregation})`}</Title>
        {isLoading ? (
          <div className="h-72 flex items-center justify-center">Loading...</div>
        ) : (
          <ExplorerChart data={data} state={state} />
        )}
      </Card>

      {/* Save / Share */}
      <div className="flex gap-2">
        <Button onClick={() => saveView(state)}>Save View</Button>
        <Button variant="secondary" onClick={() => copyShareLink(state)}>Copy Link</Button>
      </div>
    </div>
  );
}
```

---

## 七、完整页面结构

```typescript
// src/pages/Metrics.tsx
import { Tabs, TabsList, TabsTrigger, TabsContent } from '@tremor/react';
import { TabRenderer } from '@/components/metrics/TabRenderer';
import { ExplorerTab } from './metrics/ExplorerTab';
import {
  overviewTabConfig,
  routesTabConfig,
  apiKeysTabConfig,
  providersTabConfig,
  errorsTabConfig,
  costsTabConfig,
} from '@/config/metrics-tabs';

export function MetricsPage() {
  const [activeTab, setActiveTab] = useState('overview');
  const [timeRange, setTimeRange] = useState<TimeRange>(getDefaultTimeRange());

  return (
    <div className="p-6 space-y-6">
      {/* Header */}
      <div className="flex justify-between items-center">
        <h1 className="text-2xl font-bold">Metrics</h1>
        <TimeRangeSelector value={timeRange} onChange={setTimeRange} />
      </div>

      {/* Tabs */}
      <Tabs value={activeTab} onValueChange={setActiveTab}>
        <TabsList>
          <TabsTrigger value="overview">Overview</TabsTrigger>
          <TabsTrigger value="routes">Routes</TabsTrigger>
          <TabsTrigger value="keys">API Keys</TabsTrigger>
          <TabsTrigger value="providers">Providers</TabsTrigger>
          <TabsTrigger value="errors">Errors</TabsTrigger>
          <TabsTrigger value="costs">Costs</TabsTrigger>
          <TabsTrigger value="explorer">Explorer</TabsTrigger>
        </TabsList>

        <TabsContent value="overview">
          <TabRenderer config={overviewTabConfig} timeRange={timeRange} />
        </TabsContent>
        <TabsContent value="routes">
          <TabRenderer config={routesTabConfig} timeRange={timeRange} />
        </TabsContent>
        <TabsContent value="keys">
          <TabRenderer config={apiKeysTabConfig} timeRange={timeRange} />
        </TabsContent>
        <TabsContent value="providers">
          <TabRenderer config={providersTabConfig} timeRange={timeRange} />
        </TabsContent>
        <TabsContent value="errors">
          <TabRenderer config={errorsTabConfig} timeRange={timeRange} />
        </TabsContent>
        <TabsContent value="costs">
          <TabRenderer config={costsTabConfig} timeRange={timeRange} />
        </TabsContent>
        <TabsContent value="explorer">
          <ExplorerTab timeRange={timeRange} />
        </TabsContent>
      </Tabs>
    </div>
  );
}
```

---

## 八、文件结构

```
src/
├── api/
│   └── metrics.ts              # 统一 Metrics API 客户端
├── hooks/
│   └── useMetrics.ts           # 统一数据 Hook
├── lib/
│   └── metrics-transform.ts    # 数据格式转换
├── config/
│   └── metrics-tabs.ts         # Tab 配置定义
├── components/
│   └── metrics/
│       ├── MetricCard.tsx      # 指标卡片
│       ├── TimeSeriesChart.tsx # 时序图表
│       ├── BreakdownChart.tsx  # 分布图表
│       ├── MetricTable.tsx     # 指标表格
│       └── TabRenderer.tsx     # Tab 渲染器
└── pages/
    ├── Metrics.tsx             # 主页面
    └── metrics/
        └── ExplorerTab.tsx     # Explorer 实现
```

---

## 参考

- [Tremor React](https://tremor.so/) - 组件库文档
- [Prometheus](https://prometheus.io/docs/prometheus/latest/querying/basics/) - 查询模型参考
