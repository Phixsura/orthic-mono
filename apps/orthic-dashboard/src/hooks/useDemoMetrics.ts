import { useMemo } from 'react';
import { useTranslation } from 'react-i18next';
import { TFunction } from 'i18next';

// Seed-based random number generator for consistent demo data
function seededRandom(seed: number) {
  const x = Math.sin(seed++) * 10000;
  return x - Math.floor(x);
}

// Base RPM: 45,000 requests/min (fixed baseline, all time ranges calculated from this)
const BASE_RPM = 45000;

function generateTimeseries(timeRange: string, seed: number = 42) {
  const points: {
    bucket: string;
    time_bucket: string;
    request_count: number;
    input_tokens: number;
    output_tokens: number;
    total_cost_micro_cents: number;
    total_cost: number;
    avg_latency_ms: number;
    error_count: number;
  }[] = [];

  const now = new Date();
  // Align to the nearest minute
  now.setSeconds(0, 0);

  let numPoints = 24;
  let intervalMinutes = 60; // Minutes per data point

  switch (timeRange) {
    case '15m':
      numPoints = 15;
      intervalMinutes = 1;
      break;
    case '1h':
      numPoints = 12;
      intervalMinutes = 5;
      break;
    case '6h':
      numPoints = 24;
      intervalMinutes = 15;
      break;
    case '24h':
      numPoints = 24;
      intervalMinutes = 60;
      break;
    case '7d':
      numPoints = 28;
      intervalMinutes = 360; // 6 hours
      break;
    case '30d':
      numPoints = 30;
      intervalMinutes = 1440; // 24 hours
      break;
  }

  // Base request count per data point = BASE_RPM * intervalMinutes
  const baseRequestsPerPoint = BASE_RPM * intervalMinutes;

  for (let i = numPoints - 1; i >= 0; i--) {
    const time = new Date(now.getTime() - i * intervalMinutes * 60 * 1000);
    const hourOfDay = time.getHours();
    const dayOfWeek = time.getDay();

    // More natural traffic pattern
    let trafficMultiplier = 1.0;

    // Weekday vs weekend
    const isWeekend = dayOfWeek === 0 || dayOfWeek === 6;
    if (isWeekend) {
      trafficMultiplier *= 0.65 + seededRandom(seed + i * 11) * 0.1;
    }

    // Traffic distribution throughout the day (more natural curve)
    if (hourOfDay >= 2 && hourOfDay <= 6) {
      // Early morning trough
      trafficMultiplier *= 0.35 + seededRandom(seed + i * 13) * 0.1;
    } else if (hourOfDay >= 9 && hourOfDay <= 11) {
      // Morning peak
      trafficMultiplier *= 1.25 + seededRandom(seed + i * 17) * 0.15;
    } else if (hourOfDay >= 14 && hourOfDay <= 17) {
      // Afternoon peak
      trafficMultiplier *= 1.35 + seededRandom(seed + i * 19) * 0.2;
    } else if (hourOfDay >= 20 && hourOfDay <= 23) {
      // Evening secondary peak
      trafficMultiplier *= 1.1 + seededRandom(seed + i * 23) * 0.15;
    } else {
      // Other hours
      trafficMultiplier *= 0.8 + seededRandom(seed + i * 29) * 0.2;
    }

    // Add random traffic burst (5% probability)
    if (seededRandom(seed + i * 31) < 0.05) {
      trafficMultiplier *= 1.5 + seededRandom(seed + i * 37) * 0.5;
    }

    // Add random traffic dip (3% probability)
    if (seededRandom(seed + i * 41) < 0.03) {
      trafficMultiplier *= 0.4 + seededRandom(seed + i * 43) * 0.2;
    }

    // Base random fluctuation +/-15%
    const variance = 0.85 + seededRandom(seed + i * 47) * 0.3;

    const requests = Math.round(baseRequestsPerPoint * trafficMultiplier * variance);

    // Token count correlates with requests but has independent variance
    const avgInputTokens = 950 + seededRandom(seed + i * 53) * 150;
    const avgOutputTokens = 280 + seededRandom(seed + i * 59) * 80;
    const inputTokens = Math.round(requests * avgInputTokens);
    const outputTokens = Math.round(requests * avgOutputTokens);

    // Cost calculation (blended pricing)
    const costDollars = (inputTokens / 1000 * 0.0025) + (outputTokens / 1000 * 0.01);
    const costMicroCents = Math.round(costDollars * 100_000_000);

    // Latency: slightly higher under heavy traffic
    const baseLatency = 95 + seededRandom(seed + i * 61) * 45;
    const loadFactor = trafficMultiplier > 1.2 ? 1 + (trafficMultiplier - 1.2) * 0.3 : 1;
    const latency = baseLatency * loadFactor;

    // Error rate: 0.1% - 0.25%, slightly higher under heavy traffic
    const baseErrorRate = 0.001 + seededRandom(seed + i * 67) * 0.0015;
    const errorRate = baseErrorRate * (trafficMultiplier > 1.3 ? 1.2 : 1);
    const errors = Math.round(requests * errorRate);

    points.push({
      bucket: time.toISOString(),
      time_bucket: time.toISOString(),
      request_count: requests,
      input_tokens: inputTokens,
      output_tokens: outputTokens,
      total_cost_micro_cents: costMicroCents,
      total_cost: costMicroCents,
      avg_latency_ms: Math.round(latency),
      error_count: errors,
    });
  }

  return points;
}

function generateOverview(timeseries: ReturnType<typeof generateTimeseries>) {
  const totalRequests = timeseries.reduce((sum, t) => sum + t.request_count, 0);
  const totalErrors = timeseries.reduce((sum, t) => sum + t.error_count, 0);
  const totalInputTokens = timeseries.reduce((sum, t) => sum + t.input_tokens, 0);
  const totalOutputTokens = timeseries.reduce((sum, t) => sum + t.output_tokens, 0);
  const totalCost = timeseries.reduce((sum, t) => sum + t.total_cost_micro_cents, 0);
  const avgLatency = timeseries.length > 0
    ? timeseries.reduce((sum, t) => sum + t.avg_latency_ms, 0) / timeseries.length
    : 0;

  return {
    total_requests: totalRequests,
    failed_requests: totalErrors,
    success_rate: totalRequests > 0 ? ((totalRequests - totalErrors) / totalRequests) * 100 : 100,
    total_tokens: totalInputTokens + totalOutputTokens,
    total_input_tokens: totalInputTokens,
    total_output_tokens: totalOutputTokens,
    avg_latency_ms: Math.round(avgLatency),
    p50_latency_ms: Math.round(avgLatency * 0.82),
    p95_latency_ms: Math.round(avgLatency * 1.65),
    p99_latency_ms: Math.round(avgLatency * 2.3),
    total_cost_micro_cents: totalCost,
    total_cost: totalCost,
    total_cost_formatted: formatCost(totalCost / 100_000_000),
  };
}

// Format large numbers
function formatLargeNumber(n: number): string {
  if (n >= 1_000_000_000) {
    return `${(n / 1_000_000_000).toFixed(2)}B`;
  }
  if (n >= 1_000_000) {
    return `${(n / 1_000_000).toFixed(2)}M`;
  }
  if (n >= 10_000) {
    return `${(n / 1_000).toFixed(1)}K`;
  }
  if (n >= 1_000) {
    return `${(n / 1_000).toFixed(2)}K`;
  }
  return n.toLocaleString();
}

// Format cost
function formatCost(dollars: number): string {
  if (dollars >= 10000) {
    return `$${(dollars / 1000).toFixed(1)}K`;
  }
  if (dollars >= 1000) {
    return `$${(dollars / 1000).toFixed(2)}K`;
  }
  if (dollars >= 100) {
    return `$${dollars.toFixed(0)}`;
  }
  if (dollars >= 1) {
    return `$${dollars.toFixed(2)}`;
  }
  return `$${dollars.toFixed(4)}`;
}

function generateByModel(totalRequests: number, seed: number = 42) {
  const models = [
    { name: 'gpt-4o', provider: 'openai', share: 0.26 },
    { name: 'gpt-4o-mini', provider: 'openai', share: 0.21 },
    { name: 'claude-3-5-sonnet-20241022', provider: 'anthropic', share: 0.19 },
    { name: 'claude-3-5-haiku-20241022', provider: 'anthropic', share: 0.13 },
    { name: 'deepseek-chat', provider: 'deepseek', share: 0.09 },
    { name: 'gemini-2.0-flash', provider: 'google', share: 0.06 },
    { name: 'qwen-max', provider: 'dashscope', share: 0.04 },
    { name: 'doubao-pro-32k', provider: 'doubao', share: 0.02 },
  ];

  return models.map((model, idx) => {
    // Add some random variance to share
    const shareVariance = 0.9 + seededRandom(seed + idx * 71) * 0.2;
    const requests = Math.round(totalRequests * model.share * shareVariance);

    const avgInputTokens = 900 + seededRandom(seed + idx * 73) * 200;
    const avgOutputTokens = 260 + seededRandom(seed + idx * 79) * 80;
    const inputTokens = Math.round(requests * avgInputTokens);
    const outputTokens = Math.round(requests * avgOutputTokens);

    const errorRate = 0.0008 + seededRandom(seed + idx * 83) * 0.001;
    const errors = Math.round(requests * errorRate);

    const latency = 85 + seededRandom(seed + idx * 89) * 60;
    const costDollars = (inputTokens / 1000 * 0.0025) + (outputTokens / 1000 * 0.01);

    // Period-over-period change (-30% ~ +50%)
    const changePct = -30 + seededRandom(seed + idx * 91) * 80;

    // 7-day trend data (sparkline)
    const trend: number[] = [];
    let trendBase = costDollars * 0.8;
    for (let d = 0; d < 7; d++) {
      const dailyVariance = 0.85 + seededRandom(seed + idx * 93 + d * 7) * 0.3;
      const dailyCost = trendBase * dailyVariance;
      trend.push(dailyCost);
      trendBase = dailyCost * (1 + (seededRandom(seed + idx * 95 + d * 11) - 0.45) * 0.15);
    }

    // Previous period trend data (comparison curve)
    const prevTrend: number[] = [];
    let prevTrendBase = costDollars * 0.75 * (1 - changePct / 100); // Derive previous period from period-over-period change
    for (let d = 0; d < 7; d++) {
      const dailyVariance = 0.82 + seededRandom(seed + idx * 97 + d * 13) * 0.36;
      const dailyCost = prevTrendBase * dailyVariance;
      prevTrend.push(dailyCost);
      prevTrendBase = dailyCost * (1 + (seededRandom(seed + idx * 99 + d * 17) - 0.48) * 0.12);
    }

    // Anomaly flag (changes over 30% are considered anomalies)
    const isAnomaly = Math.abs(changePct) > 30;

    return {
      model: model.name,
      provider: model.provider,
      request_count: requests,
      input_tokens: inputTokens,
      output_tokens: outputTokens,
      total_tokens: inputTokens + outputTokens,
      error_count: errors,
      avg_latency_ms: Math.round(latency),
      total_cost: Math.round(costDollars * 100_000_000),
      total_cost_formatted: formatCost(costDollars),
      // Additional fields
      change_pct: changePct,
      trend,
      prev_trend: prevTrend,
      is_anomaly: isAnomaly,
    };
  });
}

function generateByRoute(totalRequests: number, seed: number = 42, t?: TFunction) {
  const routes = [
    { id: 'rt_chat_prod', name: 'Chat API (Production)', strategy: 'fallback', share: 0.32, tags: ['production', 'customer-facing'] },
    { id: 'rt_embed_prod', name: 'Embeddings Service', strategy: 'round_robin', share: 0.22, tags: ['production', 'internal'] },
    { id: 'rt_code_assist', name: 'Code Assistant', strategy: 'weighted', share: 0.18, tags: ['production', 'customer-facing'] },
    { id: 'rt_enterprise', name: 'Enterprise Gateway', strategy: 'fallback', share: 0.12, tags: ['production', 'enterprise'] },
    { id: 'rt_stream', name: 'Streaming API', strategy: 'single', share: 0.09, tags: ['production', 'streaming'] },
    { id: 'rt_batch', name: 'Batch Jobs', strategy: 'round_robin', share: 0.05, tags: ['internal', 'batch'] },
    { id: 'rt_internal', name: 'Internal Tools', strategy: 'single', share: 0.02, tags: ['internal', 'dev'] },
  ];

  // API Key pool for cross-analysis
  const apiKeyPool = [
    { id: 'ak_ios_prod', name: 'iOS App' },
    { id: 'ak_android_prod', name: 'Android App' },
    { id: 'ak_web_app', name: 'Web Application' },
    { id: 'ak_ent_alpha', name: 'Enterprise - Alpha' },
    { id: 'ak_ent_beta', name: 'Enterprise - Beta' },
  ];

  // Model pool for cross-analysis
  const modelPool = [
    'gpt-4o', 'gpt-4o-mini', 'claude-3-5-sonnet-20241022', 'claude-3-5-haiku-20241022',
    'deepseek-chat', 'gemini-2.0-flash', 'qwen-max'
  ];

  return routes.map((route, idx) => {
    const shareVariance = 0.92 + seededRandom(seed + idx * 97) * 0.16;
    const requests = Math.round(totalRequests * route.share * shareVariance);

    const avgInputTokens = 920 + seededRandom(seed + idx * 101) * 180;
    const avgOutputTokens = 270 + seededRandom(seed + idx * 103) * 70;
    const inputTokens = Math.round(requests * avgInputTokens);
    const outputTokens = Math.round(requests * avgOutputTokens);

    const errorRate = 0.0006 + seededRandom(seed + idx * 107) * 0.0012;
    const errors = Math.round(requests * errorRate);

    const latency = 80 + seededRandom(seed + idx * 109) * 55;
    const costDollars = (inputTokens / 1000 * 0.0025) + (outputTokens / 1000 * 0.01);

    // Period-over-period change (-25% ~ +60%)
    const changePct = -25 + seededRandom(seed + idx * 111) * 85;

    // 7-day trend data (sparkline)
    const trend: number[] = [];
    let trendBase = costDollars * 0.75;
    for (let d = 0; d < 7; d++) {
      const dailyVariance = 0.8 + seededRandom(seed + idx * 113 + d * 7) * 0.4;
      const dailyCost = trendBase * dailyVariance;
      trend.push(dailyCost);
      trendBase = dailyCost * (1 + (seededRandom(seed + idx * 115 + d * 11) - 0.45) * 0.2);
    }

    // Previous period trend data (comparison curve)
    const prevTrend: number[] = [];
    let prevTrendBase = costDollars * 0.7 * (1 - changePct / 100);
    for (let d = 0; d < 7; d++) {
      const dailyVariance = 0.78 + seededRandom(seed + idx * 123 + d * 13) * 0.38;
      const dailyCost = prevTrendBase * dailyVariance;
      prevTrend.push(dailyCost);
      prevTrendBase = dailyCost * (1 + (seededRandom(seed + idx * 125 + d * 17) - 0.47) * 0.14);
    }

    // Anomaly flag
    const isAnomaly = Math.abs(changePct) > 35;

    // Cross-analysis - which Models this Route uses (2-4 models)
    const numModels = 2 + Math.floor(seededRandom(seed + idx * 117) * 3);
    const shuffledModels = [...modelPool].sort(() => seededRandom(seed + idx * 119) - 0.5);
    const selectedModels = shuffledModels.slice(0, numModels);

    // Allocate share to each model
    let remainingShare = 100;
    const modelBreakdown = selectedModels.map((model, mIdx) => {
      const isLast = mIdx === selectedModels.length - 1;
      const share = isLast ? remainingShare : Math.round(remainingShare * (0.3 + seededRandom(seed + idx * 121 + mIdx) * 0.4));
      remainingShare -= share;
      const modelCost = costDollars * (share / 100);
      return {
        model,
        share,
        cost: modelCost,
        requests: Math.round(requests * (share / 100)),
      };
    }).sort((a, b) => b.share - a.share);

    // API Key distribution (2-4 keys)
    const numApiKeys = 2 + Math.floor(seededRandom(seed + idx * 127) * 3);
    const shuffledApiKeys = [...apiKeyPool].sort(() => seededRandom(seed + idx * 129) - 0.5);
    const selectedApiKeys = shuffledApiKeys.slice(0, numApiKeys);

    let remainingApiKeyShare = 100;
    const apiKeyBreakdown = selectedApiKeys.map((apiKey, aIdx) => {
      const isLast = aIdx === selectedApiKeys.length - 1;
      const share = isLast ? remainingApiKeyShare : Math.round(remainingApiKeyShare * (0.25 + seededRandom(seed + idx * 131 + aIdx) * 0.4));
      remainingApiKeyShare -= share;
      return {
        api_key_id: apiKey.id,
        api_key_name: apiKey.name,
        share,
        cost: costDollars * (share / 100),
        requests: Math.round(requests * (share / 100)),
      };
    }).sort((a, b) => b.share - a.share);

    // Request trend (7-day)
    const requestTrend: number[] = [];
    let reqTrendBase = requests * 0.8 / 7;
    for (let d = 0; d < 7; d++) {
      const dailyVariance = 0.75 + seededRandom(seed + idx * 133 + d * 7) * 0.5;
      requestTrend.push(Math.round(reqTrendBase * dailyVariance));
      reqTrendBase = reqTrendBase * (1 + (seededRandom(seed + idx * 135 + d * 11) - 0.45) * 0.15);
    }

    // Success rate trend (7-day)
    const successRate = requests > 0 ? ((requests - errors) / requests) * 100 : 100;
    const successRateTrend: number[] = [];
    for (let d = 0; d < 7; d++) {
      const dailyVariance = 0.995 + seededRandom(seed + idx * 137 + d * 7) * 0.01;
      successRateTrend.push(Math.min(100, successRate * dailyVariance));
    }

    // Latency trend (7-day)
    const latencyTrend: number[] = [];
    let latTrendBase = latency * 0.9;
    for (let d = 0; d < 7; d++) {
      const dailyVariance = 0.85 + seededRandom(seed + idx * 139 + d * 7) * 0.3;
      latencyTrend.push(Math.round(latTrendBase * dailyVariance));
      latTrendBase = latTrendBase * (1 + (seededRandom(seed + idx * 141 + d * 11) - 0.48) * 0.12);
    }

    // Health score (0-100)
    // Based on success rate (40%), latency (30%), change trend (30%)
    const successScore = Math.min(40, successRate * 0.4);
    const latencyScore = Math.max(0, 30 - (latency / 300) * 30); // 300ms+ scores 0
    const trendScore = changePct > 20 ? 15 : changePct > 0 ? 25 : changePct > -15 ? 30 : 20;
    const healthScore = Math.round(successScore + latencyScore + trendScore);

    // Health status
    const healthStatus: 'healthy' | 'degraded' | 'unhealthy' =
      healthScore >= 80 ? 'healthy' : healthScore >= 60 ? 'degraded' : 'unhealthy';

    // Anomaly details
    const anomalyDetails: string[] = [];
    if (successRate < 98) anomalyDetails.push(t ? t('demo.anomaly.lowSuccessRate') : 'Low success rate');
    if (latency > 150) anomalyDetails.push(t ? t('demo.anomaly.highLatency') : 'High latency');
    if (changePct > 30) anomalyDetails.push(t ? t('demo.anomaly.costGrowingFast') : 'Cost growing too fast');
    if (changePct < -20) anomalyDetails.push(t ? t('demo.anomaly.requestDropSignificant') : 'Significant request drop');

    return {
      route_id: route.id,
      route_name: route.name,
      strategy: route.strategy,
      tags: route.tags,
      request_count: requests,
      input_tokens: inputTokens,
      output_tokens: outputTokens,
      total_tokens: inputTokens + outputTokens,
      error_count: errors,
      success_rate: successRate,
      avg_latency_ms: Math.round(latency),
      p95_latency_ms: Math.round(latency * 1.65),
      p99_latency_ms: Math.round(latency * 2.3),
      total_cost_formatted: formatCost(costDollars),
      total_cost_micro_cents: Math.round(costDollars * 100_000_000),
      // Additional fields
      change_pct: changePct,
      trend,
      prev_trend: prevTrend,
      is_anomaly: isAnomaly,
      model_breakdown: modelBreakdown,
      api_key_breakdown: apiKeyBreakdown,
      request_trend: requestTrend,
      success_rate_trend: successRateTrend,
      latency_trend: latencyTrend,
      health_score: healthScore,
      health_status: healthStatus,
      anomaly_details: anomalyDetails,
    };
  });
}

function generateByApiKey(totalRequests: number, seed: number = 42) {
  const keys = [
    { id: 'ak_ios_prod', name: 'iOS App (Prod)', prefix: 'ork_ios', share: 0.24 },
    { id: 'ak_android_prod', name: 'Android App (Prod)', prefix: 'ork_and', share: 0.21 },
    { id: 'ak_web_app', name: 'Web Application', prefix: 'ork_web', share: 0.19 },
    { id: 'ak_ent_alpha', name: 'Enterprise - Alpha Corp', prefix: 'ork_ent', share: 0.14 },
    { id: 'ak_ent_beta', name: 'Enterprise - Beta Inc', prefix: 'ork_ent', share: 0.11 },
    { id: 'ak_partner', name: 'Partner API', prefix: 'ork_ptn', share: 0.06 },
    { id: 'ak_internal', name: 'Internal Services', prefix: 'ork_int', share: 0.04 },
    { id: 'ak_staging', name: 'Staging', prefix: 'ork_stg', share: 0.01, enabled: false },
  ];

  // Route pool for cross-analysis
  const routePool = [
    { id: 'rt_chat_prod', name: 'Chat API' },
    { id: 'rt_embed_prod', name: 'Embeddings' },
    { id: 'rt_code_assist', name: 'Code Assistant' },
    { id: 'rt_enterprise', name: 'Enterprise' },
    { id: 'rt_stream', name: 'Streaming' },
  ];

  return keys.map((key, idx) => {
    const shareVariance = 0.9 + seededRandom(seed + idx * 113) * 0.2;
    const requests = Math.round(totalRequests * key.share * shareVariance);

    const avgInputTokens = 880 + seededRandom(seed + idx * 127) * 220;
    const avgOutputTokens = 250 + seededRandom(seed + idx * 131) * 90;
    const inputTokens = Math.round(requests * avgInputTokens);
    const outputTokens = Math.round(requests * avgOutputTokens);

    const latency = 88 + seededRandom(seed + idx * 137) * 50;
    const costDollars = (inputTokens / 1000 * 0.0025) + (outputTokens / 1000 * 0.01);

    const minutesAgo = Math.floor(seededRandom(seed + idx * 139) * 180);
    const lastUsed = new Date(Date.now() - minutesAgo * 60000);

    // Period-over-period change (-20% ~ +45%)
    const changePct = -20 + seededRandom(seed + idx * 141) * 65;

    // 7-day trend data (sparkline)
    const trend: number[] = [];
    let trendBase = costDollars * 0.8;
    for (let d = 0; d < 7; d++) {
      const dailyVariance = 0.85 + seededRandom(seed + idx * 143 + d * 7) * 0.3;
      const dailyCost = trendBase * dailyVariance;
      trend.push(dailyCost);
      trendBase = dailyCost * (1 + (seededRandom(seed + idx * 145 + d * 11) - 0.45) * 0.15);
    }

    // Previous period trend data (comparison curve)
    const prevTrend: number[] = [];
    let prevTrendBase = costDollars * 0.75 * (1 - changePct / 100);
    for (let d = 0; d < 7; d++) {
      const dailyVariance = 0.83 + seededRandom(seed + idx * 153 + d * 13) * 0.32;
      const dailyCost = prevTrendBase * dailyVariance;
      prevTrend.push(dailyCost);
      prevTrendBase = dailyCost * (1 + (seededRandom(seed + idx * 155 + d * 17) - 0.46) * 0.13);
    }

    // Anomaly flag
    const isAnomaly = Math.abs(changePct) > 30;

    // Cross-analysis - which Routes this API Key uses (2-4 routes)
    const numRoutes = 2 + Math.floor(seededRandom(seed + idx * 147) * 3);
    const shuffledRoutes = [...routePool].sort(() => seededRandom(seed + idx * 149) - 0.5);
    const selectedRoutes = shuffledRoutes.slice(0, numRoutes);

    let remainingShare = 100;
    const routeBreakdown = selectedRoutes.map((route, rIdx) => {
      const isLast = rIdx === selectedRoutes.length - 1;
      const share = isLast ? remainingShare : Math.round(remainingShare * (0.25 + seededRandom(seed + idx * 151 + rIdx) * 0.45));
      remainingShare -= share;
      return {
        route_id: route.id,
        route_name: route.name,
        share,
        cost: costDollars * (share / 100),
        requests: Math.round(requests * (share / 100)),
      };
    }).sort((a, b) => b.share - a.share);

    return {
      api_key_id: key.id,
      api_key_name: key.name,
      api_key_prefix: key.prefix,
      enabled: key.enabled !== false,
      request_count: requests,
      input_tokens: inputTokens,
      output_tokens: outputTokens,
      avg_latency_ms: Math.round(latency),
      total_cost: Math.round(costDollars * 100_000_000),
      total_cost_formatted: formatCost(costDollars),
      last_used_at: lastUsed.toISOString(),
      // Additional fields
      change_pct: changePct,
      trend,
      prev_trend: prevTrend,
      is_anomaly: isAnomaly,
      route_breakdown: routeBreakdown,
    };
  });
}

function generateErrors(totalErrors: number, seed: number = 42) {
  const errorTypes = [
    { type: 'rate_limit', label: 'Rate Limit (429)', pct: 0.31 },
    { type: 'timeout', label: 'Request Timeout', pct: 0.26 },
    { type: 'context_length', label: 'Context Too Long', pct: 0.17 },
    { type: 'invalid_request', label: 'Bad Request (400)', pct: 0.13 },
    { type: 'server_error', label: 'Server Error (5xx)', pct: 0.08 },
    { type: 'auth_error', label: 'Auth Failed (401)', pct: 0.05 },
  ];

  return errorTypes.map((err, idx) => {
    const variance = 0.85 + seededRandom(seed + idx * 149) * 0.3;
    return {
      error_type: err.type,
      label: err.label,
      count: Math.round(totalErrors * err.pct * variance),
    };
  });
}

function generateProviders(totalRequests: number, seed: number = 42) {
  // Models for each Provider
  const providerModels: Record<string, string[]> = {
    'pv_openai': ['gpt-4o', 'gpt-4o-mini', 'gpt-4-turbo', 'o1-preview'],
    'pv_anthropic': ['claude-3-5-sonnet-20241022', 'claude-3-5-haiku-20241022', 'claude-3-opus'],
    'pv_google': ['gemini-2.0-flash', 'gemini-1.5-pro', 'gemini-1.5-flash'],
    'pv_deepseek': ['deepseek-chat', 'deepseek-coder'],
    'pv_qwen': ['qwen-max', 'qwen-plus', 'qwen-turbo'],
    'pv_doubao': ['doubao-pro-32k', 'doubao-lite-32k'],
    'pv_azure': ['gpt-4o-azure', 'gpt-35-turbo'],
  };

  const providers = [
    { id: 'pv_openai', name: 'OpenAI', type: 'openai', share: 0.34 },
    { id: 'pv_anthropic', name: 'Anthropic', type: 'anthropic', share: 0.26 },
    { id: 'pv_google', name: 'Google AI', type: 'google', share: 0.14 },
    { id: 'pv_deepseek', name: 'DeepSeek', type: 'deepseek', share: 0.11 },
    { id: 'pv_qwen', name: 'Qwen', type: 'dashscope', share: 0.08 },
    { id: 'pv_doubao', name: 'Doubao', type: 'doubao', share: 0.05 },
    { id: 'pv_azure', name: 'Azure OpenAI', type: 'azure', share: 0.02, enabled: false },
  ];

  return providers.map((p, idx) => {
    const variance = 0.92 + seededRandom(seed + idx * 151) * 0.16;
    const requests = Math.round(totalRequests * p.share * variance);

    // Calculate cost
    const avgInputTokens = 900 + seededRandom(seed + idx * 153) * 200;
    const avgOutputTokens = 260 + seededRandom(seed + idx * 155) * 80;
    const inputTokens = Math.round(requests * avgInputTokens);
    const outputTokens = Math.round(requests * avgOutputTokens);
    const costDollars = (inputTokens / 1000 * 0.0025) + (outputTokens / 1000 * 0.01);

    // Period-over-period change
    const changePct = -25 + seededRandom(seed + idx * 157) * 70;

    // 7-day trend
    const trend: number[] = [];
    let trendBase = costDollars * 0.75;
    for (let d = 0; d < 7; d++) {
      const dailyVariance = 0.8 + seededRandom(seed + idx * 159 + d * 7) * 0.4;
      trend.push(trendBase * dailyVariance);
      trendBase = trendBase * (1 + (seededRandom(seed + idx * 161 + d * 11) - 0.45) * 0.18);
    }

    // Previous period trend (comparison curve)
    const prevTrend: number[] = [];
    let prevTrendBase = costDollars * 0.7 * (1 - changePct / 100);
    for (let d = 0; d < 7; d++) {
      const dailyVariance = 0.78 + seededRandom(seed + idx * 171 + d * 13) * 0.42;
      prevTrend.push(prevTrendBase * dailyVariance);
      prevTrendBase = prevTrendBase * (1 + (seededRandom(seed + idx * 173 + d * 17) - 0.47) * 0.16);
    }

    // Anomaly flag
    const isAnomaly = Math.abs(changePct) > 35;

    // Model distribution
    const models = providerModels[p.id] || [];
    let remainingShare = 100;
    const modelBreakdown = models.map((model, mIdx) => {
      const isLast = mIdx === models.length - 1;
      const share = isLast ? remainingShare : Math.round(remainingShare * (0.3 + seededRandom(seed + idx * 163 + mIdx) * 0.35));
      remainingShare -= share;
      return {
        model,
        share,
        cost: costDollars * (share / 100),
        requests: Math.round(requests * (share / 100)),
      };
    }).sort((a, b) => b.share - a.share);

    return {
      ...p,
      enabled: p.enabled !== false,
      request_count: requests,
      avg_latency_ms: Math.round(78 + seededRandom(seed + idx * 165) * 55),
      error_rate: Math.round((0.08 + seededRandom(seed + idx * 167) * 0.14) * 100) / 100,
      created_at: new Date(Date.now() - (120 - idx * 15) * 24 * 3600000).toISOString(),
      // Additional fields
      total_cost: Math.round(costDollars * 100_000_000),
      change_pct: changePct,
      trend,
      prev_trend: prevTrend,
      is_anomaly: isAnomaly,
      model_breakdown: modelBreakdown,
    };
  });
}

function generateCostBreakdown(totalCostMicroCents: number, seed: number = 42) {
  const totalCostDollars = totalCostMicroCents / 100_000_000;
  const days = 30;
  const dailyCosts: { date: string; cost: number }[] = [];

  for (let i = days - 1; i >= 0; i--) {
    const date = new Date(Date.now() - i * 24 * 3600000);
    const dayOfWeek = date.getDay();
    const isWeekend = dayOfWeek === 0 || dayOfWeek === 6;

    const weekendFactor = isWeekend ? 0.65 : 1;
    const variance = 0.75 + seededRandom(seed + i * 167) * 0.5;
    const dailyCost = (totalCostDollars / days) * variance * weekendFactor;

    dailyCosts.push({
      date: date.toISOString().split('T')[0],
      cost: dailyCost,
    });
  }

  return {
    total_cost: totalCostDollars,
    by_day: dailyCosts,
    by_provider: [
      { provider: 'openai', cost: totalCostDollars * 0.40 },
      { provider: 'anthropic', cost: totalCostDollars * 0.28 },
      { provider: 'google', cost: totalCostDollars * 0.13 },
      { provider: 'deepseek', cost: totalCostDollars * 0.09 },
      { provider: 'dashscope', cost: totalCostDollars * 0.06 },
      { provider: 'doubao', cost: totalCostDollars * 0.04 },
    ],
  };
}

// Generate cache statistics
function generateCacheStats(totalRequests: number, totalCostDollars: number, seed: number = 42) {
  // Cache hit rate 18% - 32%
  const hitRate = 0.18 + seededRandom(seed + 201) * 0.14;
  const cacheHits = Math.round(totalRequests * hitRate);
  const cacheMisses = totalRequests - cacheHits;

  // Assume cache hits save on average $0.002/request
  const avgSavingsPerHit = 0.002 + seededRandom(seed + 203) * 0.001;
  const totalSavings = cacheHits * avgSavingsPerHit;

  // Stats by category
  const semanticHits = Math.round(cacheHits * 0.65);
  const exactHits = cacheHits - semanticHits;

  return {
    enabled: true,
    hit_rate: hitRate * 100,
    total_hits: cacheHits,
    total_misses: cacheMisses,
    semantic_hits: semanticHits,
    exact_hits: exactHits,
    total_savings: totalSavings,
    avg_savings_per_hit: avgSavingsPerHit,
    savings_percentage: totalCostDollars > 0 ? (totalSavings / (totalCostDollars + totalSavings)) * 100 : 0,
    // Cache effectiveness by model
    by_model: [
      { model: 'gpt-4o', hit_rate: 22 + seededRandom(seed + 211) * 8, savings: totalSavings * 0.35 },
      { model: 'gpt-4o-mini', hit_rate: 28 + seededRandom(seed + 213) * 10, savings: totalSavings * 0.25 },
      { model: 'claude-3-5-sonnet', hit_rate: 18 + seededRandom(seed + 215) * 6, savings: totalSavings * 0.22 },
      { model: 'claude-3-5-haiku', hit_rate: 32 + seededRandom(seed + 217) * 8, savings: totalSavings * 0.12 },
      { model: 'deepseek-chat', hit_rate: 25 + seededRandom(seed + 219) * 10, savings: totalSavings * 0.06 },
    ],
  };
}

// Generate budget data
function generateBudgetData(totalCostDollars: number, _seed: number = 42) {
  // Monthly budget (slightly above actual cost, within reasonable range)
  const monthlyBudget = Math.round(totalCostDollars * 30 / 7 * 1.2); // Assuming 7-day data, extrapolate to monthly and add 20% margin
  const currentMonthSpent = totalCostDollars * 30 / 7 * (new Date().getDate() / 30); // Estimate current month spend based on day of month
  const usagePercentage = (currentMonthSpent / monthlyBudget) * 100;

  // Projected end-of-month cost
  const daysInMonth = new Date(new Date().getFullYear(), new Date().getMonth() + 1, 0).getDate();
  const dailyAvg = currentMonthSpent / new Date().getDate();
  const projectedMonthEnd = dailyAvg * daysInMonth;

  // Warning thresholds
  const warningThreshold = 80;
  const criticalThreshold = 95;

  return {
    monthly_budget: monthlyBudget,
    current_spent: currentMonthSpent,
    usage_percentage: usagePercentage,
    projected_month_end: projectedMonthEnd,
    projected_percentage: (projectedMonthEnd / monthlyBudget) * 100,
    warning_threshold: warningThreshold,
    critical_threshold: criticalThreshold,
    is_warning: usagePercentage >= warningThreshold,
    is_critical: usagePercentage >= criticalThreshold,
    days_remaining: daysInMonth - new Date().getDate(),
    daily_budget_remaining: (monthlyBudget - currentMonthSpent) / (daysInMonth - new Date().getDate()),
    // Budget by department/team (demo)
    by_team: [
      { team: 'Product', budget: monthlyBudget * 0.35, spent: currentMonthSpent * 0.38 },
      { team: 'Engineering', budget: monthlyBudget * 0.30, spent: currentMonthSpent * 0.28 },
      { team: 'Research', budget: monthlyBudget * 0.20, spent: currentMonthSpent * 0.22 },
      { team: 'Operations', budget: monthlyBudget * 0.15, spent: currentMonthSpent * 0.12 },
    ],
  };
}

// Generate hourly heatmap data (by hour and day of week)
function generateHourlyHeatmap(totalRequests: number, totalCostDollars: number, seed: number = 42, t?: TFunction) {
  const heatmapData: { day: number; hour: number; requests: number; cost: number; dayName: string }[] = [];
  const dayNames = t
    ? [t('demo.days.sun'), t('demo.days.mon'), t('demo.days.tue'), t('demo.days.wed'), t('demo.days.thu'), t('demo.days.fri'), t('demo.days.sat')]
    : ['Sun', 'Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat'];

  // Allocate requests and cost to each time slot
  for (let day = 0; day < 7; day++) {
    for (let hour = 0; hour < 24; hour++) {
      // Calculate traffic ratio for this time slot
      let multiplier = 1.0;

      // Lower weekend traffic
      const isWeekend = day === 0 || day === 6;
      if (isWeekend) {
        multiplier *= 0.6;
      }

      // Hourly distribution
      if (hour >= 2 && hour <= 6) {
        multiplier *= 0.25; // Early morning trough
      } else if (hour >= 9 && hour <= 11) {
        multiplier *= 1.4; // Morning peak
      } else if (hour >= 14 && hour <= 17) {
        multiplier *= 1.5; // Afternoon peak
      } else if (hour >= 20 && hour <= 23) {
        multiplier *= 1.2; // Evening
      } else {
        multiplier *= 0.8;
      }

      // Add random fluctuation
      const variance = 0.8 + seededRandom(seed + day * 100 + hour * 7) * 0.4;
      multiplier *= variance;

      // Calculate requests and cost for this time slot (168 = 7 * 24 hours)
      const slotRequests = Math.round((totalRequests / 168) * multiplier);
      const slotCost = (totalCostDollars / 168) * multiplier;

      heatmapData.push({
        day,
        hour,
        dayName: dayNames[day],
        requests: slotRequests,
        cost: slotCost,
      });
    }
  }

  // Calculate peak/trough time slots
  const sorted = [...heatmapData].sort((a, b) => b.cost - a.cost);
  const peakHours = sorted.slice(0, 5);
  const lowHours = sorted.slice(-5).reverse();

  return {
    data: heatmapData,
    peak_hours: peakHours,
    low_hours: lowHours,
    max_cost: Math.max(...heatmapData.map(h => h.cost)),
    min_cost: Math.min(...heatmapData.map(h => h.cost)),
    weekday_avg: heatmapData.filter(h => h.day >= 1 && h.day <= 5).reduce((sum, h) => sum + h.cost, 0) / 120,
    weekend_avg: heatmapData.filter(h => h.day === 0 || h.day === 6).reduce((sum, h) => sum + h.cost, 0) / 48,
  };
}

// Generate cost anomaly attribution analysis
function generateCostAnomalies(
  timeseries: ReturnType<typeof generateTimeseries>,
  byModel: ReturnType<typeof generateByModel>,
  byRoute: ReturnType<typeof generateByRoute>,
  seed: number = 42,
  t?: TFunction,
) {
  const anomalies: {
    time: string;
    cost_change_pct: number;
    primary_cause: string;
    cause_type: 'model' | 'route' | 'traffic' | 'unknown';
    details: string;
    impact: number;
  }[] = [];

  // Analyze anomalies in the time series data
  for (let i = 1; i < timeseries.length; i++) {
    const prev = timeseries[i - 1];
    const curr = timeseries[i];
    const prevCost = prev.total_cost_micro_cents / 100_000_000;
    const currCost = curr.total_cost_micro_cents / 100_000_000;

    if (prevCost > 0) {
      const changePct = ((currCost - prevCost) / prevCost) * 100;

      // Consider it an anomaly if change exceeds 30%
      if (Math.abs(changePct) > 30) {
        // Randomly attribute to different causes
        const causeRand = seededRandom(seed + i * 300);
        let primaryCause: string;
        let causeType: 'model' | 'route' | 'traffic' | 'unknown';
        let details: string;

        if (causeRand < 0.35) {
          // Attribute to model
          const model = byModel[Math.floor(seededRandom(seed + i * 301) * Math.min(3, byModel.length))];
          primaryCause = model?.model ?? 'gpt-4o';
          causeType = 'model';
          details = changePct > 0
            ? `${primaryCause} ${t ? t('demo.cause.usageIncrease') : 'usage increased'} ${Math.abs(changePct * 0.7).toFixed(0)}%`
            : `${primaryCause} ${t ? t('demo.cause.usageDecrease') : 'usage decreased'} ${Math.abs(changePct * 0.6).toFixed(0)}%`;
        } else if (causeRand < 0.65) {
          // Attribute to route
          const route = byRoute[Math.floor(seededRandom(seed + i * 302) * Math.min(3, byRoute.length))];
          primaryCause = route?.route_name ?? 'Chat API';
          causeType = 'route';
          details = changePct > 0
            ? `${primaryCause} ${t ? t('demo.cause.requestSurge') : 'request surge'}`
            : `${primaryCause} ${t ? t('demo.cause.requestDrop') : 'request drop'}`;
        } else if (causeRand < 0.85) {
          // Attribute to traffic
          primaryCause = t ? t('demo.cause.overallTrafficChange') : 'Overall traffic change';
          causeType = 'traffic';
          details = changePct > 0
            ? (t ? t('demo.cause.trafficIncreaseDetail') : 'Overall request volume increased, possibly due to marketing or product launch')
            : (t ? t('demo.cause.trafficDecreaseDetail') : 'Overall request volume decreased, possibly due to degradation or reduced activity');
        } else {
          primaryCause = t ? t('demo.cause.unknownFactor') : 'Unknown factor';
          causeType = 'unknown';
          details = t ? t('demo.cause.needsInvestigation') : 'Needs further investigation';
        }

        anomalies.push({
          time: curr.time_bucket,
          cost_change_pct: changePct,
          primary_cause: primaryCause,
          cause_type: causeType,
          details,
          impact: Math.abs(currCost - prevCost),
        });
      }
    }
  }

  // Return only the most significant anomalies
  return anomalies
    .sort((a, b) => Math.abs(b.cost_change_pct) - Math.abs(a.cost_change_pct))
    .slice(0, 8);
}

export function useDemoMetrics(timeRange: string) {
  const { t } = useTranslation();

  return useMemo(() => {
    const seed = 42;
    const timeseries = generateTimeseries(timeRange, seed);
    const overview = generateOverview(timeseries);

    const totalRequests = overview.total_requests;
    const totalErrors = overview.failed_requests;
    const totalCostDollars = overview.total_cost_micro_cents / 100_000_000;

    const byModel = generateByModel(totalRequests, seed);
    const byRoute = generateByRoute(totalRequests, seed, t);
    const byApiKey = generateByApiKey(totalRequests, seed);
    const errors = generateErrors(totalErrors, seed);
    const providers = generateProviders(totalRequests, seed);
    const costs = generateCostBreakdown(overview.total_cost_micro_cents, seed);

    // Cache stats
    const cacheStats = generateCacheStats(totalRequests, totalCostDollars, seed);

    // Budget data
    const budget = generateBudgetData(totalCostDollars, seed);

    // Hourly heatmap
    const hourlyHeatmap = generateHourlyHeatmap(totalRequests, totalCostDollars, seed, t);

    // Cost anomaly attribution
    const costAnomalies = generateCostAnomalies(timeseries, byModel, byRoute, seed, t);

    return {
      overview,
      timeseries,
      byModel,
      byRoute,
      byApiKey,
      errors,
      providers,
      costs,
      // Additional data
      cacheStats,
      budget,
      hourlyHeatmap,
      costAnomalies,
      // Formatting utility functions
      formatNumber: formatLargeNumber,
      formatCost,
      routeMetrics: byRoute.map(r => ({
        route_id: r.route_id,
        route_name: r.route_name,
        request_count: r.request_count,
        total_requests: r.request_count,
        total_tokens: r.total_tokens,
        error_count: r.error_count,
        success_rate: r.success_rate,
        avg_latency_ms: r.avg_latency_ms,
        p95_latency_ms: r.p95_latency_ms,
        p99_latency_ms: r.p99_latency_ms,
        qps: Math.round(r.request_count / 3600),
        total_cost_formatted: r.total_cost_formatted,
      })),
      errorBreakdown: errors.map(e => ({
        error_type: e.error_type,
        count: e.count,
        percentage: totalErrors > 0 ? (e.count / totalErrors) * 100 : 0,
      })),
    };
  }, [timeRange, t]);
}

export type DemoMetrics = ReturnType<typeof useDemoMetrics>;
