/**
 * Time Utilities for Metrics Explorer
 */

import type { TimeRangeValue } from '@/components/TimeRangePicker';
import { timeRangeValueToDateRange, getBucketSizeFromTimeRange } from '@/components/TimeRangePicker';

/**
 * Parse bucket size string to seconds
 */
export function parseBucketSizeToSeconds(bucketSize: string): number {
  const match = bucketSize.match(/^(\d+)([smhdwMy])$/);
  if (!match) return 60;
  const [, num, unit] = match;
  const multipliers: Record<string, number> = {
    s: 1,
    m: 60,
    h: 3600,
    d: 86400,
    w: 604800, // 7 days
    M: 2592000, // 30 days (approximate month)
    y: 31536000, // 365 days (approximate year)
  };
  return parseInt(num, 10) * (multipliers[unit] || 60);
}

/**
 * Generate full time range timestamps with bucket size
 */
export function generateFullTimeRange(timeRangeValue: TimeRangeValue): number[] {
  const { start_date, end_date } = timeRangeValueToDateRange(timeRangeValue);
  const startTs = Math.floor(new Date(start_date).getTime() / 1000);
  const endTs = Math.floor(new Date(end_date).getTime() / 1000);
  const bucketSize = getBucketSizeFromTimeRange(timeRangeValue);
  const bucketSizeSeconds = parseBucketSizeToSeconds(bucketSize);

  const timestamps: number[] = [];
  for (let ts = startTs; ts <= endTs; ts += bucketSizeSeconds) {
    timestamps.push(ts);
  }
  return timestamps;
}

/**
 * Calculate effective step based on minInterval and bucket size
 */
export function getEffectiveStep(minInterval: string, bucketSize: string): string {
  // If minInterval is set (not auto), use it as the minimum
  if (minInterval !== 'auto') {
    // Parse both to seconds and take the larger one
    const minIntervalSeconds = parseBucketSizeToSeconds(minInterval);
    const bucketSizeSeconds = parseBucketSizeToSeconds(bucketSize);
    const effectiveSeconds = Math.max(minIntervalSeconds, bucketSizeSeconds);
    // Convert back to step format
    if (effectiveSeconds >= 3600) return `${Math.floor(effectiveSeconds / 3600)}h`;
    if (effectiveSeconds >= 60) return `${Math.floor(effectiveSeconds / 60)}m`;
    return `${effectiveSeconds}s`;
  }
  return bucketSize;
}
