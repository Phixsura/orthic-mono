/**
 * Local Storage Cache with Compression
 *
 * Provides compressed localStorage caching for dashboard data.
 * Uses smart compression (only for large content) to optimize storage.
 */

import {
  smartCompress,
  smartDecompress,
  isCompressedContent,
  isCompressionSupported,
} from './compression';

// Storage keys
const STORAGE_PREFIX = 'orthic_dashboard_';
const CACHE_VERSION = 'v1';

/**
 * Cache entry metadata
 */
interface CacheEntry<T> {
  version: string;
  timestamp: number;
  compressed: boolean;
  data: T | string;
}

/**
 * Storage quota info
 */
interface StorageQuotaInfo {
  used: number;
  available: number;
  percentage: number;
}

/**
 * Build storage key with prefix
 */
function buildKey(key: string): string {
  return `${STORAGE_PREFIX}${CACHE_VERSION}_${key}`;
}

/**
 * Save data to localStorage with smart compression
 */
export async function saveToCache<T>(key: string, data: T): Promise<boolean> {
  try {
    const compressedData = await smartCompress(data);
    const isCompressed = typeof compressedData === 'string' && isCompressedContent(compressedData);

    const entry: CacheEntry<T> = {
      version: CACHE_VERSION,
      timestamp: Date.now(),
      compressed: isCompressed,
      data: compressedData as T | string,
    };

    const json = JSON.stringify(entry);
    localStorage.setItem(buildKey(key), json);
    return true;
  } catch (error) {
    console.error(`[LocalStorageCache] Failed to save ${key}:`, error);

    // If compression fails, try without compression
    try {
      const entry: CacheEntry<T> = {
        version: CACHE_VERSION,
        timestamp: Date.now(),
        compressed: false,
        data,
      };
      localStorage.setItem(buildKey(key), JSON.stringify(entry));
      return true;
    } catch (fallbackError) {
      console.error(`[LocalStorageCache] Fallback save also failed:`, fallbackError);
      return false;
    }
  }
}

/**
 * Load data from localStorage with auto-decompression
 */
export async function loadFromCache<T>(key: string): Promise<T | null> {
  try {
    const json = localStorage.getItem(buildKey(key));
    if (!json) return null;

    const entry = JSON.parse(json) as CacheEntry<T>;

    // Version check
    if (entry.version !== CACHE_VERSION) {
      console.warn(`[LocalStorageCache] Version mismatch for ${key}, clearing`);
      localStorage.removeItem(buildKey(key));
      return null;
    }

    // Decompress if needed
    if (entry.compressed && typeof entry.data === 'string') {
      return await smartDecompress<T>(entry.data);
    }

    return entry.data as T;
  } catch (error) {
    console.error(`[LocalStorageCache] Failed to load ${key}:`, error);
    return null;
  }
}

/**
 * Remove item from cache
 */
export function removeFromCache(key: string): void {
  localStorage.removeItem(buildKey(key));
}

/**
 * Clear all cached dashboard data
 */
export function clearAllCache(): void {
  const keysToRemove: string[] = [];

  for (let i = 0; i < localStorage.length; i++) {
    const key = localStorage.key(i);
    if (key?.startsWith(STORAGE_PREFIX)) {
      keysToRemove.push(key);
    }
  }

  keysToRemove.forEach((key) => localStorage.removeItem(key));
}

/**
 * Get cache entry metadata without loading full data
 */
export function getCacheMetadata(key: string): { timestamp: number; compressed: boolean; size: number } | null {
  try {
    const json = localStorage.getItem(buildKey(key));
    if (!json) return null;

    const entry = JSON.parse(json) as CacheEntry<unknown>;
    return {
      timestamp: entry.timestamp,
      compressed: entry.compressed,
      size: json.length,
    };
  } catch {
    return null;
  }
}

/**
 * Get storage quota info (estimate)
 */
export async function getStorageQuotaInfo(): Promise<StorageQuotaInfo> {
  // Try to use Storage API if available
  if ('storage' in navigator && 'estimate' in navigator.storage) {
    try {
      const estimate = await navigator.storage.estimate();
      return {
        used: estimate.usage ?? 0,
        available: estimate.quota ?? 0,
        percentage: estimate.quota ? (estimate.usage ?? 0) / estimate.quota * 100 : 0,
      };
    } catch {
      // Fall through to manual calculation
    }
  }

  // Manual calculation for localStorage
  let used = 0;
  for (let i = 0; i < localStorage.length; i++) {
    const key = localStorage.key(i);
    if (key) {
      const value = localStorage.getItem(key);
      if (value) {
        used += key.length + value.length;
      }
    }
  }

  // localStorage typically has 5-10MB limit
  const estimated_quota = 5 * 1024 * 1024; // 5MB

  return {
    used: used * 2, // UTF-16 encoding
    available: estimated_quota,
    percentage: (used * 2) / estimated_quota * 100,
  };
}

/**
 * Check if compression is supported
 */
export function isCacheCompressionSupported(): boolean {
  return isCompressionSupported();
}

/**
 * List all cached dashboard keys
 */
export function listCachedKeys(): string[] {
  const keys: string[] = [];
  const prefix = `${STORAGE_PREFIX}${CACHE_VERSION}_`;

  for (let i = 0; i < localStorage.length; i++) {
    const key = localStorage.key(i);
    if (key?.startsWith(prefix)) {
      keys.push(key.slice(prefix.length));
    }
  }

  return keys;
}

// ==================== Dashboard-specific cache functions ====================

/**
 * Cache key generators
 */
export const CacheKeys = {
  dashboard: (id: string) => `dashboard_${id}`,
  dashboardList: () => 'dashboard_list',
  project: (id: string) => `project_${id}`,
  projectList: () => 'project_list',
  draft: (id: string) => `draft_${id}`,
} as const;

/**
 * Save dashboard draft (for auto-save)
 */
export async function saveDashboardDraft<T>(dashboardId: string, data: T): Promise<boolean> {
  return saveToCache(CacheKeys.draft(dashboardId), data);
}

/**
 * Load dashboard draft
 */
export async function loadDashboardDraft<T>(dashboardId: string): Promise<T | null> {
  return loadFromCache<T>(CacheKeys.draft(dashboardId));
}

/**
 * Clear dashboard draft
 */
export function clearDashboardDraft(dashboardId: string): void {
  removeFromCache(CacheKeys.draft(dashboardId));
}

/**
 * Check if draft exists
 */
export function hasDashboardDraft(dashboardId: string): boolean {
  return getCacheMetadata(CacheKeys.draft(dashboardId)) !== null;
}
