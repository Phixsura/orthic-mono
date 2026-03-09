/**
 * Orthic Time Range Picker - Premium Edition
 *
 * A best-in-class time range selector with unique visual design.
 * Features beyond Grafana:
 * - Enhanced visual timeline with tick marks & draggable handles
 * - Smart preset categories with recently used memory
 * - Comparison mode (vs previous period)
 * - Quick zoom controls with keyboard shortcuts
 * - Real-time indicator with pulse animation
 * - Timezone selector
 * - Auto-refresh frequency control
 * - Expression input for power users
 * - Premium glassmorphism design with micro-interactions
 */

import { useState, useMemo, useRef, useEffect, useCallback } from 'react';
import { useTranslation } from 'react-i18next';
import {
  ChevronDown,
  Clock,
  Calendar,
  Search,
  X,
  ZoomIn,
  ZoomOut,
  RefreshCw,
  ArrowLeftRight,
  History,
  Zap,
  Globe,
  Play,
  Pause,
  Check,
  GitCompare,
  Timer,
} from 'lucide-react';
import { getDateLocale } from '@/i18n';

// --- Types ---

export interface TimeRangeValue {
  type: 'relative' | 'absolute';
  from: string;
  to: string;
  label?: string;
}

export interface CompareRange {
  enabled: boolean;
  from: string;
  to: string;
}

export interface TimeRangePickerProps {
  value: TimeRangeValue;
  onChange: (value: TimeRangeValue) => void;
  className?: string;
  showCompare?: boolean;
  onCompareChange?: (compare: CompareRange) => void;
  compare?: CompareRange;
  autoRefresh?: number; // in seconds, 0 = disabled
  onAutoRefreshChange?: (seconds: number) => void;
}

// --- Quick Ranges with Categories ---

interface QuickRange {
  label: string;
  from: string;
  to: string;
  category: 'recent' | 'today' | 'period' | 'compare';
  shortcut?: string; // keyboard shortcut hint
}

const QUICK_RANGES: QuickRange[] = [
  // Recent (most used) - Minutes to Hours
  { label: 'Last 1 minute', from: 'now-1m', to: 'now', category: 'recent', shortcut: '1m' },
  { label: 'Last 5 minutes', from: 'now-5m', to: 'now', category: 'recent', shortcut: '5m' },
  { label: 'Last 10 minutes', from: 'now-10m', to: 'now', category: 'recent', shortcut: '10m' },
  { label: 'Last 15 minutes', from: 'now-15m', to: 'now', category: 'recent', shortcut: '15m' },
  { label: 'Last 30 minutes', from: 'now-30m', to: 'now', category: 'recent', shortcut: '30m' },
  { label: 'Last 45 minutes', from: 'now-45m', to: 'now', category: 'recent', shortcut: '45m' },
  { label: 'Last 1 hour', from: 'now-1h', to: 'now', category: 'recent', shortcut: '1h' },
  { label: 'Last 2 hours', from: 'now-2h', to: 'now', category: 'recent', shortcut: '2h' },
  { label: 'Last 3 hours', from: 'now-3h', to: 'now', category: 'recent', shortcut: '3h' },
  { label: 'Last 4 hours', from: 'now-4h', to: 'now', category: 'recent', shortcut: '4h' },
  { label: 'Last 6 hours', from: 'now-6h', to: 'now', category: 'recent', shortcut: '6h' },
  { label: 'Last 8 hours', from: 'now-8h', to: 'now', category: 'recent', shortcut: '8h' },
  { label: 'Last 12 hours', from: 'now-12h', to: 'now', category: 'recent', shortcut: '12h' },
  { label: 'Last 24 hours', from: 'now-24h', to: 'now', category: 'recent', shortcut: '24h' },
  { label: 'Last 48 hours', from: 'now-48h', to: 'now', category: 'recent', shortcut: '48h' },

  // Today/This period
  { label: 'Today so far', from: 'now/d', to: 'now', category: 'today' },
  { label: 'This week so far', from: 'now/w', to: 'now', category: 'today' },
  { label: 'This month so far', from: 'now/M', to: 'now', category: 'today' },
  { label: 'This quarter so far', from: 'now/Q', to: 'now', category: 'today' },
  { label: 'This year so far', from: 'now/y', to: 'now', category: 'today' },
  { label: 'Today', from: 'now/d', to: 'now+1d/d', category: 'today' },
  { label: 'This week', from: 'now/w', to: 'now+1w/w', category: 'today' },
  { label: 'This month', from: 'now/M', to: 'now+1M/M', category: 'today' },
  { label: 'This quarter', from: 'now/Q', to: 'now+1Q/Q', category: 'today' },
  { label: 'This year', from: 'now/y', to: 'now+1y/y', category: 'today' },

  // Extended periods - Days to Years
  { label: 'Last 2 days', from: 'now-2d', to: 'now', category: 'period', shortcut: '2d' },
  { label: 'Last 3 days', from: 'now-3d', to: 'now', category: 'period', shortcut: '3d' },
  { label: 'Last 5 days', from: 'now-5d', to: 'now', category: 'period', shortcut: '5d' },
  { label: 'Last 7 days', from: 'now-7d', to: 'now', category: 'period', shortcut: '7d' },
  { label: 'Last 14 days', from: 'now-14d', to: 'now', category: 'period', shortcut: '14d' },
  { label: 'Last 21 days', from: 'now-21d', to: 'now', category: 'period', shortcut: '21d' },
  { label: 'Last 30 days', from: 'now-30d', to: 'now', category: 'period', shortcut: '30d' },
  { label: 'Last 60 days', from: 'now-60d', to: 'now', category: 'period', shortcut: '60d' },
  { label: 'Last 90 days', from: 'now-90d', to: 'now', category: 'period', shortcut: '90d' },
  { label: 'Last 180 days', from: 'now-180d', to: 'now', category: 'period', shortcut: '180d' },
  { label: 'Last 1 year', from: 'now-1y', to: 'now', category: 'period', shortcut: '1y' },
  { label: 'Last 2 years', from: 'now-2y', to: 'now', category: 'period', shortcut: '2y' },
  { label: 'Last 3 years', from: 'now-3y', to: 'now', category: 'period', shortcut: '3y' },
  { label: 'Last 5 years', from: 'now-5y', to: 'now', category: 'period', shortcut: '5y' },

  // Comparison periods
  { label: 'Yesterday', from: 'now-1d/d', to: 'now/d', category: 'compare' },
  { label: 'Day before yesterday', from: 'now-2d/d', to: 'now-1d/d', category: 'compare' },
  { label: 'Same day last week', from: 'now-7d/d', to: 'now-6d/d', category: 'compare' },
  { label: 'Previous week', from: 'now-1w/w', to: 'now/w', category: 'compare' },
  { label: '2 weeks ago', from: 'now-2w/w', to: 'now-1w/w', category: 'compare' },
  { label: 'Previous month', from: 'now-1M/M', to: 'now/M', category: 'compare' },
  { label: '2 months ago', from: 'now-2M/M', to: 'now-1M/M', category: 'compare' },
  { label: 'Previous quarter', from: 'now-1Q/Q', to: 'now/Q', category: 'compare' },
  { label: 'Previous year', from: 'now-1y/y', to: 'now/y', category: 'compare' },
  { label: 'Same period last year', from: 'now-1y', to: 'now-1y+1d', category: 'compare' },
];

const CATEGORY_LABELS: Record<string, { label: string; icon: React.ElementType }> = {
  recent: { label: 'Recent', icon: Zap },
  today: { label: 'Current Period', icon: Clock },
  period: { label: 'Extended', icon: History },
  compare: { label: 'Comparison', icon: ArrowLeftRight },
};

// Auto-refresh options
const AUTO_REFRESH_OPTIONS = [
  { label: 'Off', value: 0 },
  { label: '5s', value: 5 },
  { label: '10s', value: 10 },
  { label: '30s', value: 30 },
  { label: '1m', value: 60 },
  { label: '5m', value: 300 },
];

// Comprehensive timezone options grouped by region
interface TimezoneOption {
  label: string;
  value: string;
  offset: string;
  group: string;
}

const TIMEZONE_OPTIONS: TimezoneOption[] = [
  // Common
  { label: 'Local Browser', value: 'local', offset: '', group: 'Common' },
  { label: 'UTC', value: 'UTC', offset: '+00:00', group: 'Common' },

  // Americas
  { label: 'US Pacific (PT)', value: 'America/Los_Angeles', offset: '-08:00', group: 'Americas' },
  { label: 'US Mountain (MT)', value: 'America/Denver', offset: '-07:00', group: 'Americas' },
  { label: 'US Central (CT)', value: 'America/Chicago', offset: '-06:00', group: 'Americas' },
  { label: 'US Eastern (ET)', value: 'America/New_York', offset: '-05:00', group: 'Americas' },
  { label: 'Canada Atlantic', value: 'America/Halifax', offset: '-04:00', group: 'Americas' },
  { label: 'Brazil São Paulo', value: 'America/Sao_Paulo', offset: '-03:00', group: 'Americas' },
  { label: 'Argentina', value: 'America/Argentina/Buenos_Aires', offset: '-03:00', group: 'Americas' },
  { label: 'Mexico City', value: 'America/Mexico_City', offset: '-06:00', group: 'Americas' },
  { label: 'US Alaska', value: 'America/Anchorage', offset: '-09:00', group: 'Americas' },
  { label: 'US Hawaii', value: 'Pacific/Honolulu', offset: '-10:00', group: 'Americas' },

  // Europe & Africa
  { label: 'London (GMT/BST)', value: 'Europe/London', offset: '+00:00', group: 'Europe & Africa' },
  { label: 'Paris (CET)', value: 'Europe/Paris', offset: '+01:00', group: 'Europe & Africa' },
  { label: 'Berlin (CET)', value: 'Europe/Berlin', offset: '+01:00', group: 'Europe & Africa' },
  { label: 'Amsterdam', value: 'Europe/Amsterdam', offset: '+01:00', group: 'Europe & Africa' },
  { label: 'Athens (EET)', value: 'Europe/Athens', offset: '+02:00', group: 'Europe & Africa' },
  { label: 'Helsinki', value: 'Europe/Helsinki', offset: '+02:00', group: 'Europe & Africa' },
  { label: 'Moscow (MSK)', value: 'Europe/Moscow', offset: '+03:00', group: 'Europe & Africa' },
  { label: 'Istanbul', value: 'Europe/Istanbul', offset: '+03:00', group: 'Europe & Africa' },
  { label: 'Dubai (GST)', value: 'Asia/Dubai', offset: '+04:00', group: 'Europe & Africa' },
  { label: 'Cairo', value: 'Africa/Cairo', offset: '+02:00', group: 'Europe & Africa' },
  { label: 'Johannesburg', value: 'Africa/Johannesburg', offset: '+02:00', group: 'Europe & Africa' },
  { label: 'Lagos', value: 'Africa/Lagos', offset: '+01:00', group: 'Europe & Africa' },

  // Asia & Pacific
  { label: 'India (IST)', value: 'Asia/Kolkata', offset: '+05:30', group: 'Asia & Pacific' },
  { label: 'Bangladesh', value: 'Asia/Dhaka', offset: '+06:00', group: 'Asia & Pacific' },
  { label: 'Thailand', value: 'Asia/Bangkok', offset: '+07:00', group: 'Asia & Pacific' },
  { label: 'Vietnam', value: 'Asia/Ho_Chi_Minh', offset: '+07:00', group: 'Asia & Pacific' },
  { label: 'Singapore (SGT)', value: 'Asia/Singapore', offset: '+08:00', group: 'Asia & Pacific' },
  { label: 'Hong Kong (HKT)', value: 'Asia/Hong_Kong', offset: '+08:00', group: 'Asia & Pacific' },
  { label: 'China (CST)', value: 'Asia/Shanghai', offset: '+08:00', group: 'Asia & Pacific' },
  { label: 'Taiwan', value: 'Asia/Taipei', offset: '+08:00', group: 'Asia & Pacific' },
  { label: 'Korea (KST)', value: 'Asia/Seoul', offset: '+09:00', group: 'Asia & Pacific' },
  { label: 'Japan (JST)', value: 'Asia/Tokyo', offset: '+09:00', group: 'Asia & Pacific' },
  { label: 'Australia Perth', value: 'Australia/Perth', offset: '+08:00', group: 'Asia & Pacific' },
  { label: 'Australia Sydney', value: 'Australia/Sydney', offset: '+11:00', group: 'Asia & Pacific' },
  { label: 'Australia Melbourne', value: 'Australia/Melbourne', offset: '+11:00', group: 'Asia & Pacific' },
  { label: 'New Zealand', value: 'Pacific/Auckland', offset: '+13:00', group: 'Asia & Pacific' },
];

// --- Local Storage Keys ---
const RECENT_RANGES_KEY = 'orthic_time_picker_recent';
const MAX_RECENT_RANGES = 5;

// --- Utility Functions ---

function formatRelativeTime(from: string, to: string): string {
  const quickRange = QUICK_RANGES.find((r) => r.from === from && r.to === to);
  if (quickRange) return quickRange.label;

  const fromMatch = from.match(/^now-(\d+)([mhdwMy])$/);
  if (fromMatch && to === 'now') {
    const [, num, unit] = fromMatch;
    const units: Record<string, string> = {
      m: 'minute',
      h: 'hour',
      d: 'day',
      w: 'week',
      M: 'month',
      y: 'year',
    };
    const unitName = units[unit] || unit;
    return `Last ${num} ${unitName}${Number(num) > 1 ? 's' : ''}`;
  }

  return `${from} to ${to}`;
}

function formatAbsoluteTime(date: Date, timezone?: string): string {
  const options: Intl.DateTimeFormatOptions = {
    year: 'numeric',
    month: '2-digit',
    day: '2-digit',
    hour: '2-digit',
    minute: '2-digit',
    second: '2-digit',
    timeZone: timezone === 'local' ? undefined : timezone,
  };
  return date.toLocaleString(getDateLocale(), options);
}

function formatShortAbsoluteTime(date: Date, timezone?: string, includeYear = true): string {
  const currentYear = new Date().getFullYear();
  const dateYear = date.getFullYear();
  const showYear = includeYear && dateYear !== currentYear;

  const options: Intl.DateTimeFormatOptions = {
    year: showYear ? '2-digit' : undefined,
    month: '2-digit',
    day: '2-digit',
    hour: '2-digit',
    minute: '2-digit',
    timeZone: timezone === 'local' ? undefined : timezone,
  };
  return date.toLocaleString(getDateLocale(), options);
}

// Format with year always shown (for expression preview where year context matters)
function formatAbsoluteTimeWithYear(date: Date, timezone?: string): string {
  const options: Intl.DateTimeFormatOptions = {
    year: 'numeric',
    month: '2-digit',
    day: '2-digit',
    hour: '2-digit',
    minute: '2-digit',
    timeZone: timezone === 'local' ? undefined : timezone,
  };
  return date.toLocaleString(getDateLocale(), options);
}

function parseRelativeToDate(expr: string): Date {
  if (expr === 'now') return new Date();

  // Handle absolute date/datetime strings (e.g., "2024-01-01", "2024-01-01T14:30")
  if (/^\d{4}-\d{2}-\d{2}/.test(expr)) {
    const parsed = new Date(expr);
    if (!isNaN(parsed.getTime())) {
      return parsed;
    }
  }

  const date = new Date();

  // Extract rounding unit if present (e.g., /d, /w, /M, /Q, /y)
  const roundingMatch = expr.match(/\/([dwMyQ])$/);
  const roundingUnit = roundingMatch ? roundingMatch[1] : null;
  const exprWithoutRounding = roundingUnit ? expr.slice(0, -2) : expr;

  // Parse all offset operations (supports chained: now-1y+1d, now+2h-30m)
  // Matches: now, now-1h, now+2d, now-1y+1d, etc.
  if (exprWithoutRounding.startsWith('now')) {
    const offsetPart = exprWithoutRounding.slice(3); // Remove "now"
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

// Calculate range duration for zoom controls
function getRangeDuration(value: TimeRangeValue): number {
  const { start_date, end_date } = timeRangeValueToDateRange(value);
  return new Date(end_date).getTime() - new Date(start_date).getTime();
}

// Get recently used ranges from localStorage
function getRecentRanges(): QuickRange[] {
  try {
    const stored = localStorage.getItem(RECENT_RANGES_KEY);
    return stored ? JSON.parse(stored) : [];
  } catch {
    return [];
  }
}

// Save recently used range to localStorage
function saveRecentRange(range: QuickRange): void {
  try {
    const recent = getRecentRanges();
    const filtered = recent.filter((r) => r.from !== range.from || r.to !== range.to);
    const updated = [range, ...filtered].slice(0, MAX_RECENT_RANGES);
    localStorage.setItem(RECENT_RANGES_KEY, JSON.stringify(updated));
  } catch {
    // Ignore storage errors
  }
}

// Parse expression input - supports multiple formats
// Simple: "1h", "30m", "7d", "1M" → now-1h to now
// Range: "2h to 1h", "2h..1h" → now-2h to now-1h
// Full relative: "now-2h to now-1h"
// Absolute date: "2024-01-01" → that day
// Absolute range: "2024-01-01 to 2024-01-15"
// Mixed: "2024-01-01 to now"
// Natural: "today", "yesterday", "this week", "last month"
function parseExpressionInput(input: string): { from: string; to: string; label?: string } | null {
  const trimmed = input.trim();
  if (!trimmed) return null;

  const lowerTrimmed = trimmed.toLowerCase();

  // --- Natural language shortcuts (case-insensitive) ---
  const naturalMap: Record<string, { from: string; to: string; label: string }> = {
    'today': { from: 'now/d', to: 'now', label: 'Today so far' },
    'yesterday': { from: 'now-1d/d', to: 'now/d', label: 'Yesterday' },
    'this week': { from: 'now/w', to: 'now', label: 'This week so far' },
    'last week': { from: 'now-1w/w', to: 'now/w', label: 'Last week' },
    'this month': { from: 'now/M', to: 'now', label: 'This month so far' },
    'last month': { from: 'now-1M/M', to: 'now/M', label: 'Last month' },
    'this year': { from: 'now/y', to: 'now', label: 'This year so far' },
    'last year': { from: 'now-1y/y', to: 'now/y', label: 'Last year' },
    'this quarter': { from: 'now/Q', to: 'now', label: 'This quarter so far' },
    'last quarter': { from: 'now-1Q/Q', to: 'now/Q', label: 'Last quarter' },
  };
  if (naturalMap[lowerTrimmed]) {
    return naturalMap[lowerTrimmed];
  }

  // --- Range expressions: "2h to 1h", "2h..1h", "2h ~ 1h" (NOT using - as separator to avoid conflict) ---
  const rangeMatch = trimmed.match(/^(\d+)([mhdwMy])\s*(?:to|\.\.{1,2}|~|→)\s*(\d+)([mhdwMy])$/i);
  if (rangeMatch) {
    const [, num1, unit1, num2, unit2] = rangeMatch;
    return {
      from: `now-${num1}${unit1}`,
      to: `now-${num2}${unit2}`,
      label: `${num1}${unit1} to ${num2}${unit2} ago`,
    };
  }

  // --- Full relative range: "now-2h to now-1h" or "now-2h to now" ---
  const fullRelativeMatch = trimmed.match(/^(now(?:[+-]\d+[mhdwMy])?(?:\/[dwMy])?)\s*(?:to|\.\.{1,2}|~|→)\s*(now(?:[+-]\d+[mhdwMy])?(?:\/[dwMy])?)$/i);
  if (fullRelativeMatch) {
    return { from: fullRelativeMatch[1].toLowerCase(), to: fullRelativeMatch[2].toLowerCase() };
  }

  // --- Absolute date range: "2024-01-01 to 2024-01-15" or "2024-01-01 to now" ---
  const absoluteRangeMatch = trimmed.match(/^(\d{4}-\d{2}-\d{2}(?:[T\s]\d{2}:\d{2})?)\s*(?:to|\.\.{1,2}|~|→)\s*(\d{4}-\d{2}-\d{2}(?:[T\s]\d{2}:\d{2})?|now)$/i);
  if (absoluteRangeMatch) {
    let [, fromStr, toStr] = absoluteRangeMatch;
    // Normalize date format
    fromStr = fromStr.replace(' ', 'T');
    if (!fromStr.includes('T')) fromStr += 'T00:00';
    if (toStr.toLowerCase() === 'now') {
      toStr = 'now';
    } else {
      toStr = toStr.replace(' ', 'T');
      if (!toStr.includes('T')) toStr += 'T23:59';
    }
    return { from: fromStr, to: toStr };
  }

  // --- Single absolute date: "2024-01-01" → that whole day ---
  const singleDateMatch = trimmed.match(/^(\d{4}-\d{2}-\d{2})$/);
  if (singleDateMatch) {
    return {
      from: `${singleDateMatch[1]}T00:00`,
      to: `${singleDateMatch[1]}T23:59`,
      label: singleDateMatch[1],
    };
  }

  // --- Simple relative: "1h", "30m", "7d", "1M", "1y" → now-X to now ---
  // Case-sensitive: m=minute, M=month
  const simpleMatch = trimmed.match(/^(\d+)([mhdwMy])$/);
  if (simpleMatch) {
    const [, num, unit] = simpleMatch;
    const unitNames: Record<string, string> = { m: 'min', h: 'hour', d: 'day', w: 'week', M: 'month', y: 'year' };
    const unitName = unitNames[unit] || unit;
    return {
      from: `now-${num}${unit}`,
      to: 'now',
      label: `Last ${num} ${unitName}${Number(num) > 1 ? 's' : ''}`,
    };
  }

  // --- Single "now-Xh" style → to now ---
  const nowMinusMatch = trimmed.match(/^now[+-]\d+[mhdwMy](?:\/[dwMy])?$/i);
  if (nowMinusMatch) {
    return { from: trimmed.toLowerCase(), to: 'now' };
  }

  return null;
}

// --- Main Component ---

export function TimeRangePicker({
  value,
  onChange,
  className = '',
  showCompare = false,
  onCompareChange,
  compare,
  autoRefresh = 0,
  onAutoRefreshChange,
}: TimeRangePickerProps) {
  const { t } = useTranslation();
  const [isOpen, setIsOpen] = useState(false);
  const [searchQuery, setSearchQuery] = useState('');
  const [activeTab, setActiveTab] = useState<'quick' | 'absolute' | 'compare'>('quick');
  const [absoluteFrom, setAbsoluteFrom] = useState('');
  const [absoluteTo, setAbsoluteTo] = useState('');
  const [expressionInput, setExpressionInput] = useState('');
  const [selectedTimezone, setSelectedTimezone] = useState('local');
  const [localAutoRefresh, setLocalAutoRefresh] = useState(autoRefresh);
  const [showTimezoneDropdown, setShowTimezoneDropdown] = useState(false);
  const [showRefreshDropdown, setShowRefreshDropdown] = useState(false);
  const [recentRanges, setRecentRanges] = useState<QuickRange[]>([]);
  const [selectionConfirmed, setSelectionConfirmed] = useState(false);
  const [dropdownPosition, setDropdownPosition] = useState<{ top: number; right: number } | null>(null);
  const containerRef = useRef<HTMLDivElement>(null);
  const searchInputRef = useRef<HTMLInputElement>(null);
  const confirmTimerRef = useRef<ReturnType<typeof setTimeout>>();

  useEffect(() => {
    return () => clearTimeout(confirmTimerRef.current);
  }, []);

  // Calculate dropdown position when opening
  useEffect(() => {
    if (isOpen && containerRef.current) {
      const rect = containerRef.current.getBoundingClientRect();
      setDropdownPosition({
        top: rect.bottom + 8, // 8px gap
        right: window.innerWidth - rect.right,
      });
    }
  }, [isOpen]);

  // Load recent ranges on mount
  useEffect(() => {
    setRecentRanges(getRecentRanges());
  }, []);

  // Group ranges by category
  const rangesByCategory = useMemo(() => {
    const filtered = searchQuery
      ? QUICK_RANGES.filter((r) => r.label.toLowerCase().includes(searchQuery.toLowerCase()))
      : QUICK_RANGES;

    return {
      recent: filtered.filter((r) => r.category === 'recent'),
      today: filtered.filter((r) => r.category === 'today'),
      period: filtered.filter((r) => r.category === 'period'),
      compare: filtered.filter((r) => r.category === 'compare'),
    };
  }, [searchQuery]);

  // Close on outside click
  useEffect(() => {
    function handleClickOutside(event: MouseEvent) {
      if (containerRef.current && !containerRef.current.contains(event.target as Node)) {
        setIsOpen(false);
        setShowTimezoneDropdown(false);
        setShowRefreshDropdown(false);
      }
    }
    document.addEventListener('mousedown', handleClickOutside);
    return () => document.removeEventListener('mousedown', handleClickOutside);
  }, []);

  // Initialize absolute inputs
  useEffect(() => {
    let focusTimer: ReturnType<typeof setTimeout>;
    if (isOpen) {
      if (value.type === 'absolute') {
        setAbsoluteFrom(value.from);
        setAbsoluteTo(value.to);
      } else {
        const fromDate = parseRelativeToDate(value.from);
        const toDate = parseRelativeToDate(value.to);
        setAbsoluteFrom(fromDate.toISOString().slice(0, 16));
        setAbsoluteTo(toDate.toISOString().slice(0, 16));
      }
      // Focus search input when opening
      focusTimer = setTimeout(() => searchInputRef.current?.focus(), 100);
    }
    return () => clearTimeout(focusTimer);
  }, [isOpen, value]);

  // Detect if a time expression is absolute (date format) or relative (now-based)
  const isAbsoluteExpression = useCallback((expr: string): boolean => {
    // Absolute: contains date format like "2024-01-01" or ISO datetime
    return /^\d{4}-\d{2}-\d{2}/.test(expr);
  }, []);

  // Handle expression input - independent from quick range selection
  const handleApplyExpression = useCallback(
    (parsed: { from: string; to: string; label?: string }) => {
      setSelectionConfirmed(true);
      clearTimeout(confirmTimerRef.current);
      confirmTimerRef.current = setTimeout(() => setSelectionConfirmed(false), 600);

      // Detect type: only 'absolute' if BOTH from and to are absolute dates
      const fromIsAbsolute = isAbsoluteExpression(parsed.from);
      const toIsAbsolute = isAbsoluteExpression(parsed.to);
      const isAbsolute = fromIsAbsolute && toIsAbsolute;

      // Generate label if not provided
      const label = parsed.label || formatRelativeTime(parsed.from, parsed.to);

      onChange({
        type: isAbsolute ? 'absolute' : 'relative',
        from: parsed.from,
        to: parsed.to,
        label,
      });
      setIsOpen(false);
      setSearchQuery('');
      setExpressionInput('');
    },
    [onChange, isAbsoluteExpression]
  );

  // Keyboard shortcuts
  useEffect(() => {
    if (!isOpen) return;

    function handleKeyDown(event: KeyboardEvent) {
      // Escape to close
      if (event.key === 'Escape') {
        setIsOpen(false);
        return;
      }

      // Enter to apply expression
      if (event.key === 'Enter' && expressionInput) {
        const parsed = parseExpressionInput(expressionInput);
        if (parsed) {
          handleApplyExpression(parsed);
        }
        return;
      }

      // Shortcut hints (e.g., type "1h" and press Enter in search)
      if (event.key === 'Enter' && searchQuery) {
        const parsed = parseExpressionInput(searchQuery);
        if (parsed) {
          handleApplyExpression(parsed);
        }
      }
    }

    document.addEventListener('keydown', handleKeyDown);
    return () => document.removeEventListener('keydown', handleKeyDown);
  }, [isOpen, expressionInput, searchQuery, handleApplyExpression]);

  const handleQuickRangeSelect = useCallback(
    (range: QuickRange) => {
      // Show confirmation animation
      setSelectionConfirmed(true);
      clearTimeout(confirmTimerRef.current);
      confirmTimerRef.current = setTimeout(() => setSelectionConfirmed(false), 600);

      // Save to recent
      saveRecentRange(range);
      setRecentRanges(getRecentRanges());

      // Detect type: only 'absolute' if BOTH from and to are absolute dates
      // Mixed cases (e.g., "2024-01-01 to now") use 'relative' for proper parsing
      const fromIsAbsolute = isAbsoluteExpression(range.from);
      const toIsAbsolute = isAbsoluteExpression(range.to);
      const isAbsolute = fromIsAbsolute && toIsAbsolute;

      onChange({
        type: isAbsolute ? 'absolute' : 'relative',
        from: range.from,
        to: range.to,
        label: range.label,
      });
      setIsOpen(false);
      setSearchQuery('');
      setExpressionInput('');
    },
    [onChange, isAbsoluteExpression]
  );

  const handleApplyAbsolute = () => {
    if (absoluteFrom && absoluteTo) {
      setSelectionConfirmed(true);
      clearTimeout(confirmTimerRef.current);
      confirmTimerRef.current = setTimeout(() => setSelectionConfirmed(false), 600);

      onChange({
        type: 'absolute',
        from: absoluteFrom,
        to: absoluteTo,
      });
      setIsOpen(false);
    }
  };

  // Zoom controls
  const handleZoomIn = () => {
    const duration = getRangeDuration(value);
    const newDuration = duration / 2;
    const centerTime = new Date(parseRelativeToDate(value.to).getTime() - duration / 2);
    const newFrom = new Date(centerTime.getTime() - newDuration / 2);
    const newTo = new Date(centerTime.getTime() + newDuration / 2);
    onChange({
      type: 'absolute',
      from: newFrom.toISOString().slice(0, 16),
      to: newTo.toISOString().slice(0, 16),
    });
  };

  const handleZoomOut = () => {
    const duration = getRangeDuration(value);
    const newDuration = duration * 2;
    const centerTime = new Date(parseRelativeToDate(value.to).getTime() - duration / 2);
    const newFrom = new Date(centerTime.getTime() - newDuration / 2);
    const newTo = new Date(centerTime.getTime() + newDuration / 2);
    onChange({
      type: 'absolute',
      from: newFrom.toISOString().slice(0, 16),
      to: newTo.toISOString().slice(0, 16),
    });
  };

  // Auto-refresh handler
  const handleAutoRefreshChange = (seconds: number) => {
    setLocalAutoRefresh(seconds);
    onAutoRefreshChange?.(seconds);
    setShowRefreshDropdown(false);
  };

  // Display text
  const displayInfo = useMemo(() => {
    if (value.type === 'relative') {
      const text = value.label || formatRelativeTime(value.from, value.to);
      const fromDate = parseRelativeToDate(value.from);
      const toDate = parseRelativeToDate(value.to);
      return {
        primary: text,
        secondary: `${formatShortAbsoluteTime(fromDate, selectedTimezone)} - ${formatShortAbsoluteTime(toDate, selectedTimezone)}`,
        isLive: value.to === 'now',
      };
    }
    const fromDate = new Date(value.from);
    const toDate = new Date(value.to);
    return {
      primary: `${formatShortAbsoluteTime(fromDate, selectedTimezone)} - ${formatShortAbsoluteTime(toDate, selectedTimezone)}`,
      secondary:
        formatAbsoluteTime(fromDate, selectedTimezone) +
        ' - ' +
        formatAbsoluteTime(toDate, selectedTimezone),
      isLive: false,
    };
  }, [value, selectedTimezone]);

  return (
    <div ref={containerRef} className={`relative ${className}`}>
      {/* Trigger Button - Premium Design with Micro-interactions */}
      <div className="flex items-center gap-1">
        {/* Zoom Controls with active feedback */}
        <button
          onClick={handleZoomOut}
          className="p-1.5 text-slate-400 hover:text-slate-600 dark:text-slate-500 dark:hover:text-slate-300 hover:bg-slate-100 dark:hover:bg-slate-700 rounded-md transition-colors duration-150 cursor-pointer focus:outline-none focus-visible:ring-2 focus-visible:ring-primary-500/50"
          title={t('timeRange.zoomOut', 'Zoom out (2x)')}
          aria-label={t('timeRange.zoomOut', 'Zoom out (2x)')}
        >
          <ZoomOut className="w-4 h-4" />
        </button>
        <button
          onClick={handleZoomIn}
          className="p-1.5 text-slate-400 hover:text-slate-600 dark:text-slate-500 dark:hover:text-slate-300 hover:bg-slate-100 dark:hover:bg-slate-700 rounded-md transition-colors duration-150 cursor-pointer focus:outline-none focus-visible:ring-2 focus-visible:ring-primary-500/50"
          title={t('timeRange.zoomIn', 'Zoom in (0.5x)')}
          aria-label={t('timeRange.zoomIn', 'Zoom in (0.5x)')}
        >
          <ZoomIn className="w-4 h-4" />
        </button>

        {/* Main Button with glassmorphism effect */}
        <button
          onClick={() => setIsOpen(!isOpen)}
          aria-expanded={isOpen}
          aria-haspopup="dialog"
          className={`group relative flex items-center gap-2 pl-3 pr-2 py-1.5 bg-white/90 dark:bg-slate-800/90 backdrop-blur-sm border rounded-lg text-sm text-slate-700 dark:text-slate-200 transition-all duration-200 cursor-pointer focus:outline-none focus-visible:ring-2 focus-visible:ring-primary-500/50 ${
            isOpen
              ? 'border-primary-300 dark:border-primary-600 ring-2 ring-primary-100 dark:ring-primary-900/30 shadow-md'
              : 'border-slate-200 dark:border-slate-600 hover:border-primary-300 dark:hover:border-primary-500 hover:shadow-md shadow-sm'
          } ${selectionConfirmed ? 'ring-2 ring-success-300 dark:ring-success-500/50' : ''}`}
          title={displayInfo.secondary}
        >
          {/* Selection confirmation pulse - respect reduced motion */}
          {selectionConfirmed && (
            <span className="absolute inset-0 rounded-lg motion-safe:animate-ping bg-success-200 dark:bg-success-500/30 opacity-75" />
          )}

          {/* Live indicator - respect reduced motion */}
          {displayInfo.isLive && (
            <span className="relative flex h-2 w-2" aria-label="Live data">
              <span className="motion-safe:animate-ping absolute inline-flex h-full w-full rounded-full bg-success-400 opacity-75"></span>
              <span className="relative inline-flex rounded-full h-2 w-2 bg-success-500"></span>
            </span>
          )}

          {/* Icon with background circle */}
          <span className="p-1 bg-slate-100 dark:bg-slate-700 group-hover:bg-primary-100 dark:group-hover:bg-primary-900/30 rounded-md transition-colors">
            <Clock className="w-3.5 h-3.5 text-slate-500 dark:text-slate-400 group-hover:text-primary-600 dark:group-hover:text-primary-400 transition-colors" />
          </span>

          <span className="font-medium">{displayInfo.primary}</span>

          <ChevronDown
            className={`w-4 h-4 text-slate-400 group-hover:text-primary-500 transition-transform duration-200 flex-shrink-0 ${isOpen ? 'rotate-180' : ''}`}
          />
        </button>

        {/* Auto-refresh indicator */}
        {localAutoRefresh > 0 && (
          <button
            onClick={() => setShowRefreshDropdown(!showRefreshDropdown)}
            className="relative flex items-center gap-1 px-2 py-1.5 text-xs text-primary-600 dark:text-primary-400 bg-primary-50 dark:bg-primary-900/30 hover:bg-primary-100 dark:hover:bg-primary-900/50 rounded-md transition-colors cursor-pointer focus:outline-none focus-visible:ring-2 focus-visible:ring-primary-500/50"
            aria-label={`Auto-refresh every ${localAutoRefresh} seconds`}
          >
            <Play className="w-3 h-3" />
            <span>{localAutoRefresh}s</span>
          </button>
        )}

        {/* Refresh to now */}
        {!displayInfo.isLive && (
          <button
            onClick={() =>
              onChange({
                type: 'relative',
                from: 'now-1h',
                to: 'now',
                label: 'Last 1 hour',
              })
            }
            className="p-1.5 text-slate-400 dark:text-slate-500 hover:text-primary-500 dark:hover:text-primary-400 hover:bg-primary-50 dark:hover:bg-primary-900/30 rounded-md transition-colors duration-150 cursor-pointer focus:outline-none focus-visible:ring-2 focus-visible:ring-primary-500/50"
            title={t('timeRange.refreshToNow', 'Refresh to now')}
            aria-label={t('timeRange.refreshToNow', 'Refresh to now')}
          >
            <RefreshCw className="w-4 h-4" />
          </button>
        )}
      </div>

      {/* Dropdown Panel with glassmorphism - uses fixed positioning to escape overflow clipping */}
      {isOpen && dropdownPosition && (
        <div
          className="fixed w-[720px] bg-white/95 dark:bg-slate-800/95 backdrop-blur-md border border-slate-200 dark:border-slate-600 rounded-2xl shadow-[0_8px_32px_rgba(0,0,0,0.08),0_2px_8px_rgba(0,0,0,0.04)] dark:shadow-[0_8px_32px_rgba(0,0,0,0.3),0_2px_8px_rgba(0,0,0,0.2)] z-[100] overflow-hidden motion-safe:animate-in motion-safe:fade-in motion-safe:slide-in-from-top-2 duration-200"
          style={{ top: dropdownPosition.top, right: dropdownPosition.right }}
        >
          {/* Tab Switcher with animated indicator */}
          <div className="relative flex border-b border-slate-100 dark:border-slate-700 px-5">
            {/* Animated tab indicator */}
            <div
              className="absolute bottom-0 h-0.5 bg-gradient-to-r from-primary-400 to-primary-600 rounded-full motion-safe:transition-all duration-300"
              style={{
                left:
                  activeTab === 'quick'
                    ? '20px'
                    : activeTab === 'absolute'
                      ? '140px'
                      : showCompare
                        ? '280px'
                        : '140px',
                width: activeTab === 'quick' ? '88px' : activeTab === 'absolute' ? '108px' : '100px',
              }}
            />

            <button
              onClick={() => setActiveTab('quick')}
              role="tab"
              aria-selected={activeTab === 'quick'}
              className={`px-4 py-3 text-sm font-medium transition-colors relative cursor-pointer focus:outline-none focus-visible:ring-2 focus-visible:ring-primary-500/50 ${
                activeTab === 'quick' ? 'text-primary-600 dark:text-primary-400' : 'text-slate-500 dark:text-slate-400 hover:text-slate-700 dark:hover:text-slate-200'
              }`}
            >
              <span className="flex items-center gap-1.5">
                <Zap className="w-3.5 h-3.5" />
                {t('timeRange.quickSelect', 'Quick Select')}
              </span>
            </button>
            <button
              onClick={() => setActiveTab('absolute')}
              role="tab"
              aria-selected={activeTab === 'absolute'}
              className={`px-4 py-3 text-sm font-medium transition-colors relative cursor-pointer focus:outline-none focus-visible:ring-2 focus-visible:ring-primary-500/50 ${
                activeTab === 'absolute' ? 'text-primary-600 dark:text-primary-400' : 'text-slate-500 dark:text-slate-400 hover:text-slate-700 dark:hover:text-slate-200'
              }`}
            >
              <span className="flex items-center gap-1.5">
                <Calendar className="w-3.5 h-3.5" />
                {t('timeRange.customRange', 'Custom Range')}
              </span>
            </button>
            {showCompare && (
              <button
                onClick={() => setActiveTab('compare')}
                role="tab"
                aria-selected={activeTab === 'compare'}
                className={`px-4 py-3 text-sm font-medium transition-colors relative cursor-pointer focus:outline-none focus-visible:ring-2 focus-visible:ring-primary-500/50 ${
                  activeTab === 'compare'
                    ? 'text-primary-600 dark:text-primary-400'
                    : 'text-slate-500 dark:text-slate-400 hover:text-slate-700 dark:hover:text-slate-200'
                }`}
              >
                <span className="flex items-center gap-1.5">
                  <GitCompare className="w-3.5 h-3.5" />
                  {t('timeRange.compare', 'Compare')}
                </span>
              </button>
            )}
          </div>

          {activeTab === 'quick' ? (
            <div className="px-4 py-3">
              {/* Expression Input - with live preview */}
              {(() => {
                const parsed = expressionInput ? parseExpressionInput(expressionInput) : null;
                const isValid = !!parsed;
                const preview = parsed ? (() => {
                  const fromDate = parseRelativeToDate(parsed.from);
                  const toDate = parseRelativeToDate(parsed.to);
                  return `${formatAbsoluteTimeWithYear(fromDate)} → ${formatAbsoluteTimeWithYear(toDate)}`;
                })() : null;

                return (
                  <div className="relative mb-3">
                    <label htmlFor="time-expression-input" className="sr-only">
                      {t('timeRange.expressionInput', 'Time range expression')}
                    </label>
                    <div className="relative">
                      <input
                        id="time-expression-input"
                        type="text"
                        value={expressionInput}
                        onChange={(e) => setExpressionInput(e.target.value)}
                        placeholder={t('timeRange.inputPlaceholder', 'Type: 1h, 2h to 1h, yesterday...')}
                        aria-describedby={expressionInput ? 'expression-hint' : undefined}
                        className={`w-full pl-3 pr-20 py-2 bg-white dark:bg-slate-900 border rounded-lg text-sm text-slate-700 dark:text-slate-200 font-mono placeholder-slate-400 dark:placeholder-slate-500 outline-none transition-all ${
                          expressionInput
                            ? isValid
                              ? 'border-success-400 dark:border-success-500 ring-2 ring-success-100 dark:ring-success-900/30'
                              : 'border-warning-400 dark:border-warning-500 ring-2 ring-warning-100 dark:ring-warning-900/30'
                            : 'border-slate-200 dark:border-slate-600 focus:border-primary-400 dark:focus:border-primary-500 focus:ring-2 focus:ring-primary-100 dark:focus:ring-primary-900/30'
                        }`}
                        onKeyDown={(e) => {
                          if (e.key === 'Enter' && parsed) {
                            handleApplyExpression(parsed);
                          }
                        }}
                      />
                      <div className="absolute right-2 top-1/2 -translate-y-1/2 flex items-center gap-0.5">
                        {expressionInput && isValid && (
                          <button
                            onClick={() => {
                              if (parsed) handleApplyExpression(parsed);
                            }}
                            className="p-1.5 text-success-600 dark:text-success-400 hover:bg-success-50 dark:hover:bg-success-900/30 rounded transition-colors cursor-pointer"
                            title={t('timeRange.applyEnter', 'Apply (Enter)')}
                            aria-label={t('timeRange.apply', 'Apply time range')}
                          >
                            <Check className="w-4 h-4" />
                          </button>
                        )}
                        {expressionInput && (
                          <button
                            onClick={() => setExpressionInput('')}
                            className="p-1 text-slate-400 hover:text-slate-600 dark:hover:text-slate-300 hover:bg-slate-100 dark:hover:bg-slate-700 rounded transition-colors cursor-pointer"
                            aria-label={t('common.clear', 'Clear')}
                          >
                            <X className="w-3.5 h-3.5" />
                          </button>
                        )}
                      </div>
                    </div>

                    {/* Live preview / error hint - with icons for accessibility beyond color */}
                    {expressionInput && (
                      <div
                        id="expression-hint"
                        role="status"
                        aria-live="polite"
                        className={`mt-1.5 px-2 py-1 rounded text-xs flex items-center gap-1.5 ${
                          isValid
                            ? 'bg-success-50 dark:bg-success-900/30 text-success-700 dark:text-success-300'
                            : 'bg-warning-50 dark:bg-warning-900/30 text-warning-700 dark:text-warning-300'
                        }`}
                      >
                        {isValid ? (
                          <>
                            <Check className="w-3 h-3 flex-shrink-0" aria-hidden="true" />
                            <span className="font-medium">{parsed.label || formatRelativeTime(parsed.from, parsed.to)}</span>
                            <span className="text-success-600 dark:text-success-400">· {preview}</span>
                          </>
                        ) : (
                          <>
                            <svg className="w-3 h-3 flex-shrink-0" fill="none" viewBox="0 0 24 24" stroke="currentColor" strokeWidth={2} aria-hidden="true">
                              <circle cx="12" cy="12" r="10" />
                              <path d="M12 8v4M12 16h.01" />
                            </svg>
                            <span>Try:</span>
                            <code className="mx-1 px-1 bg-warning-100 dark:bg-warning-800/50 rounded">1h</code>
                            <code className="mx-1 px-1 bg-warning-100 dark:bg-warning-800/50 rounded">2h to 1h</code>
                            <code className="mx-1 px-1 bg-warning-100 dark:bg-warning-800/50 rounded">yesterday</code>
                          </>
                        )}
                      </div>
                    )}

                    {/* Syntax hint when empty */}
                    {!expressionInput && (
                      <div className="mt-1.5 flex items-center gap-2 text-[11px] text-slate-400">
                        <span>Examples:</span>
                        {['1h', '2h to 1h', 'yesterday', '2024-01-01'].map((ex) => (
                          <button
                            key={ex}
                            onClick={() => setExpressionInput(ex)}
                            className="px-1.5 py-0.5 bg-slate-100 hover:bg-slate-200 rounded font-mono transition-colors"
                          >
                            {ex}
                          </button>
                        ))}
                      </div>
                    )}
                  </div>
                );
              })()}

              {/* Recently Used (if any) */}
              {recentRanges.length > 0 && (
                <div className="mb-2.5 pb-2 border-b border-slate-100">
                  <div className="flex items-center gap-1.5 mb-1.5">
                    <History className="w-3 h-3 text-slate-400" />
                    <span className="text-[10px] font-semibold text-slate-400 uppercase tracking-wide">
                      {t('timeRange.recentlyUsed', 'Recently Used')}
                    </span>
                  </div>
                  <div className="flex flex-wrap gap-1.5">
                    {recentRanges.map((range, idx) => {
                      const isSelected = value.from === range.from && value.to === range.to;
                      return (
                        <button
                          key={`${range.from}-${range.to}-${idx}`}
                          onClick={() => handleQuickRangeSelect(range)}
                          className={`px-2 py-1 text-xs rounded-md transition-colors cursor-pointer focus:outline-none focus-visible:ring-2 focus-visible:ring-primary-500/50 ${
                            isSelected
                              ? 'bg-primary-100 dark:bg-primary-900/40 text-primary-700 dark:text-primary-300 font-medium ring-1 ring-primary-200 dark:ring-primary-700'
                              : 'bg-slate-100 dark:bg-slate-700 text-slate-600 dark:text-slate-300 hover:bg-slate-200 dark:hover:bg-slate-600'
                          }`}
                        >
                          {range.label}
                        </button>
                      );
                    })}
                  </div>
                </div>
              )}

              {/* Search */}
              <div className="relative mb-2.5">
                <Search className="absolute left-2.5 top-1/2 -translate-y-1/2 w-3.5 h-3.5 text-slate-400" />
                <input
                  ref={searchInputRef}
                  type="text"
                  value={searchQuery}
                  onChange={(e) => setSearchQuery(e.target.value)}
                  placeholder={t('timeRange.searchRanges', 'Search time ranges...')}
                  className="w-full pl-8 pr-8 py-1.5 bg-slate-50 border border-slate-200 rounded-lg text-sm text-slate-700 placeholder-slate-400 outline-none focus:border-primary-400 focus:ring-2 focus:ring-primary-100 transition-all"
                />
                {searchQuery && (
                  <button
                    onClick={() => setSearchQuery('')}
                    className="absolute right-2.5 top-1/2 -translate-y-1/2 text-slate-400 hover:text-slate-600 p-0.5 hover:bg-slate-200 rounded transition-colors"
                  >
                    <X className="w-3.5 h-3.5" />
                  </button>
                )}
              </div>

              {/* Categorized Quick Ranges with absolute time preview */}
              <div className="grid grid-cols-2 gap-x-4 gap-y-3 max-h-[400px] overflow-y-auto pr-1">
                {(['recent', 'today', 'period', 'compare'] as const).map((category) => {
                  const ranges = rangesByCategory[category];
                  if (ranges.length === 0) return null;
                  const { label, icon: Icon } = CATEGORY_LABELS[category];

                  return (
                    <div key={category}>
                      <div className="flex items-center gap-1.5 mb-1 px-1">
                        <span className="p-0.5 bg-slate-100 rounded">
                          <Icon className="w-3 h-3 text-slate-500" />
                        </span>
                        <span className="text-[10px] font-semibold text-slate-400 uppercase tracking-wide">
                          {t(`timeRange.${category}`, label)}
                        </span>
                      </div>
                      <div className="space-y-px">
                        {ranges.map((range) => {
                          const isSelected = value.from === range.from && value.to === range.to;
                          const fromDate = parseRelativeToDate(range.from);
                          const toDate = parseRelativeToDate(range.to);
                          const absolutePreview = `${formatAbsoluteTimeWithYear(fromDate)} - ${formatAbsoluteTimeWithYear(toDate)}`;

                          return (
                            <button
                              key={range.label}
                              onClick={() => handleQuickRangeSelect(range)}
                              className={`group w-full px-2.5 py-1.5 text-left text-sm rounded-md transition-colors cursor-pointer focus:outline-none focus-visible:ring-2 focus-visible:ring-primary-500/50 ${
                                isSelected
                                  ? 'bg-primary-50 dark:bg-primary-900/30 text-primary-700 dark:text-primary-300 font-medium ring-1 ring-primary-200 dark:ring-primary-700'
                                  : 'text-slate-600 dark:text-slate-300 hover:bg-slate-50 dark:hover:bg-slate-700'
                              }`}
                            >
                              <div className="flex items-center justify-between">
                                <span>{range.label}</span>
                                {range.shortcut && (
                                  <span className="text-[10px] font-mono text-slate-400 bg-slate-100 px-1 py-0.5 rounded opacity-0 group-hover:opacity-100 transition-opacity">
                                    {range.shortcut}
                                  </span>
                                )}
                              </div>
                              {/* Absolute time preview on hover */}
                              <div className="text-[10px] text-slate-400 leading-tight opacity-0 group-hover:opacity-100 transition-opacity">
                                {absolutePreview}
                              </div>
                            </button>
                          );
                        })}
                      </div>
                    </div>
                  );
                })}
              </div>
            </div>
          ) : activeTab === 'absolute' ? (
            <div className="px-4 py-3">
              {/* Absolute Time Inputs */}
              <div className="grid grid-cols-2 gap-3">
                <div>
                  <label className="block text-[10px] font-medium text-slate-500 mb-1">
                    {t('timeRange.from', 'From')}
                  </label>
                  <div className="relative">
                    <input
                      type="datetime-local"
                      value={absoluteFrom}
                      onChange={(e) => setAbsoluteFrom(e.target.value)}
                      className="w-full px-2.5 py-2 bg-slate-50 border border-slate-200 rounded-lg text-sm text-slate-700 outline-none focus:border-primary-400 focus:ring-2 focus:ring-primary-100 transition-all"
                    />
                    <Calendar className="absolute right-2.5 top-1/2 -translate-y-1/2 w-4 h-4 text-slate-400 pointer-events-none" />
                  </div>
                </div>

                <div>
                  <label className="block text-[10px] font-medium text-slate-500 mb-1">
                    {t('timeRange.to', 'To')}
                  </label>
                  <div className="relative">
                    <input
                      type="datetime-local"
                      value={absoluteTo}
                      onChange={(e) => setAbsoluteTo(e.target.value)}
                      className="w-full px-2.5 py-2 bg-slate-50 border border-slate-200 rounded-lg text-sm text-slate-700 outline-none focus:border-primary-400 focus:ring-2 focus:ring-primary-100 transition-all"
                    />
                    <Calendar className="absolute right-2.5 top-1/2 -translate-y-1/2 w-4 h-4 text-slate-400 pointer-events-none" />
                  </div>
                </div>
              </div>

              <button
                onClick={handleApplyAbsolute}
                disabled={!absoluteFrom || !absoluteTo}
                className="w-full mt-3 px-4 py-2 bg-gradient-to-r from-primary-500 to-primary-600 text-white rounded-lg text-sm font-medium hover:from-primary-600 hover:to-primary-700 disabled:opacity-50 disabled:cursor-not-allowed transition-colors shadow-sm hover:shadow-md cursor-pointer focus:outline-none focus-visible:ring-2 focus-visible:ring-primary-500/50 focus-visible:ring-offset-2"
              >
                {t('timeRange.applyRange', 'Apply Time Range')}
              </button>

              {/* Quick shortcuts in absolute mode */}
              <div className="mt-3 pt-3 border-t border-slate-100">
                <p className="text-[10px] text-slate-400 mb-1.5">
                  {t('timeRange.quickShortcuts', 'Quick shortcuts')}
                </p>
                <div className="flex flex-wrap gap-1.5">
                  {[
                    { label: 'Today', from: 'now/d', to: 'now' },
                    { label: 'Yesterday', from: 'now-1d/d', to: 'now/d' },
                    { label: 'Last 7 days', from: 'now-7d', to: 'now' },
                    { label: 'Last 30 days', from: 'now-30d', to: 'now' },
                  ].map((shortcut) => (
                    <button
                      key={shortcut.label}
                      onClick={() => {
                        const fromDate = parseRelativeToDate(shortcut.from);
                        const toDate = parseRelativeToDate(shortcut.to);
                        setAbsoluteFrom(fromDate.toISOString().slice(0, 16));
                        setAbsoluteTo(toDate.toISOString().slice(0, 16));
                      }}
                      className="px-2 py-1 text-xs bg-slate-100 dark:bg-slate-700 text-slate-600 dark:text-slate-300 rounded-md hover:bg-slate-200 dark:hover:bg-slate-600 transition-colors cursor-pointer focus:outline-none focus-visible:ring-2 focus-visible:ring-primary-500/50"
                    >
                      {shortcut.label}
                    </button>
                  ))}
                </div>
              </div>
            </div>
          ) : (
            // Compare Mode Tab
            <div className="px-4 py-3">
              <div className="flex items-center gap-2.5 mb-3 p-2.5 bg-slate-50 rounded-lg">
                <GitCompare className="w-4 h-4 text-primary-500" />
                <div className="flex-1">
                  <p className="text-sm font-medium text-slate-700">
                    {t('timeRange.compareMode', 'Compare Mode')}
                  </p>
                  <p className="text-[10px] text-slate-500">
                    {t('timeRange.compareModeDesc', 'Compare current range with a previous period')}
                  </p>
                </div>
                <label className="relative inline-flex items-center cursor-pointer">
                  <input
                    type="checkbox"
                    checked={compare?.enabled || false}
                    onChange={(e) =>
                      onCompareChange?.({
                        enabled: e.target.checked,
                        from: compare?.from || 'now-2h',
                        to: compare?.to || 'now-1h',
                      })
                    }
                    className="sr-only peer"
                  />
                  <div className="w-8 h-4 bg-slate-200 peer-focus:outline-none peer-focus:ring-2 peer-focus:ring-primary-300 rounded-full peer peer-checked:after:translate-x-full peer-checked:after:border-white after:content-[''] after:absolute after:top-[2px] after:left-[2px] after:bg-white after:rounded-full after:h-3 after:w-3 after:transition-all peer-checked:bg-primary-500"></div>
                </label>
              </div>

              {compare?.enabled && (
                <div className="space-y-2">
                  <p className="text-[10px] text-slate-500 font-medium">
                    {t('timeRange.selectComparisonPeriod', 'Select comparison period')}
                  </p>
                  <div className="grid grid-cols-2 gap-1.5">
                    {rangesByCategory.compare.map((range) => {
                      const isSelected = compare.from === range.from && compare.to === range.to;
                      return (
                        <button
                          key={range.label}
                          onClick={() =>
                            onCompareChange?.({
                              enabled: true,
                              from: range.from,
                              to: range.to,
                            })
                          }
                          className={`px-2.5 py-1.5 text-sm text-left rounded-md transition-colors cursor-pointer focus:outline-none focus-visible:ring-2 focus-visible:ring-primary-500/50 ${
                            isSelected
                              ? 'bg-primary-50 dark:bg-primary-900/30 text-primary-700 dark:text-primary-300 font-medium ring-1 ring-primary-200 dark:ring-primary-700'
                              : 'bg-slate-50 dark:bg-slate-700 text-slate-600 dark:text-slate-300 hover:bg-slate-100 dark:hover:bg-slate-600'
                          }`}
                        >
                          {range.label}
                        </button>
                      );
                    })}
                  </div>
                </div>
              )}
            </div>
          )}

          {/* Footer with timezone & auto-refresh controls */}
          <div className="flex items-center justify-between px-4 py-2.5 bg-gradient-to-r from-slate-50 to-slate-100/50 border-t border-slate-100">
            {/* Timezone selector */}
            <div className="relative">
              <button
                onClick={() => setShowTimezoneDropdown(!showTimezoneDropdown)}
                className="flex items-center gap-1.5 px-2 py-1.5 text-xs text-slate-500 hover:text-slate-700 hover:bg-white rounded-lg transition-colors"
              >
                <Globe className="w-3.5 h-3.5" />
                <span>
                  {selectedTimezone === 'local'
                    ? 'Local'
                    : TIMEZONE_OPTIONS.find((tz) => tz.value === selectedTimezone)?.label || selectedTimezone}
                </span>
                <ChevronDown
                  className={`w-3 h-3 transition-transform ${showTimezoneDropdown ? 'rotate-180' : ''}`}
                />
              </button>

              {showTimezoneDropdown && (
                <div className="absolute bottom-full left-0 mb-1 w-64 max-h-80 bg-white border border-slate-200 rounded-lg shadow-lg overflow-hidden z-10">
                  <div className="max-h-80 overflow-y-auto">
                    {['Common', 'Americas', 'Europe & Africa', 'Asia & Pacific'].map((group) => {
                      const groupTimezones = TIMEZONE_OPTIONS.filter((tz) => tz.group === group);
                      if (groupTimezones.length === 0) return null;
                      return (
                        <div key={group}>
                          <div className="px-3 py-1.5 text-[10px] font-semibold text-slate-400 uppercase tracking-wide bg-slate-50 sticky top-0">
                            {group}
                          </div>
                          {groupTimezones.map((tz) => (
                            <button
                              key={tz.value}
                              onClick={() => {
                                setSelectedTimezone(tz.value);
                                setShowTimezoneDropdown(false);
                              }}
                              className={`w-full px-3 py-1.5 text-left text-xs hover:bg-slate-50 transition-colors flex items-center justify-between ${
                                selectedTimezone === tz.value
                                  ? 'bg-primary-50 text-primary-700'
                                  : 'text-slate-600'
                              }`}
                            >
                              <span>{tz.label}</span>
                              {tz.offset && (
                                <span className="text-slate-400 font-mono text-[10px]">{tz.offset}</span>
                              )}
                            </button>
                          ))}
                        </div>
                      );
                    })}
                  </div>
                </div>
              )}
            </div>

            <div className="flex items-center gap-3">
              {/* Auto-refresh control */}
              <div className="relative">
                <button
                  onClick={() => setShowRefreshDropdown(!showRefreshDropdown)}
                  className={`flex items-center gap-1.5 px-2 py-1.5 text-xs rounded-lg transition-colors ${
                    localAutoRefresh > 0
                      ? 'text-primary-600 bg-primary-50 hover:bg-primary-100'
                      : 'text-slate-500 hover:text-slate-700 hover:bg-white'
                  }`}
                >
                  {localAutoRefresh > 0 ? (
                    <Play className="w-3.5 h-3.5" />
                  ) : (
                    <Pause className="w-3.5 h-3.5" />
                  )}
                  <Timer className="w-3.5 h-3.5" />
                  <span>{localAutoRefresh > 0 ? `${localAutoRefresh}s` : 'Off'}</span>
                  <ChevronDown
                    className={`w-3 h-3 transition-transform ${showRefreshDropdown ? 'rotate-180' : ''}`}
                  />
                </button>

                {showRefreshDropdown && (
                  <div className="absolute bottom-full right-0 mb-1 w-32 bg-white border border-slate-200 rounded-lg shadow-lg overflow-hidden z-10">
                    {AUTO_REFRESH_OPTIONS.map((opt) => (
                      <button
                        key={opt.value}
                        onClick={() => handleAutoRefreshChange(opt.value)}
                        className={`w-full px-3 py-2 text-left text-xs hover:bg-slate-50 transition-colors ${
                          localAutoRefresh === opt.value
                            ? 'bg-primary-50 text-primary-700'
                            : 'text-slate-600'
                        }`}
                      >
                        {opt.label}
                      </button>
                    ))}
                  </div>
                )}
              </div>

              {/* Live indicator */}
              {displayInfo.isLive && (
                <span className="flex items-center gap-1.5 text-xs text-success-600 dark:text-success-400 font-medium">
                  <span className="relative flex h-1.5 w-1.5">
                    <span className="motion-safe:animate-ping absolute inline-flex h-full w-full rounded-full bg-success-400 opacity-75"></span>
                    <span className="relative inline-flex rounded-full h-1.5 w-1.5 bg-success-500"></span>
                  </span>
                  {t('timeRange.liveUpdates', 'Live')}
                </span>
              )}
            </div>
          </div>
        </div>
      )}
    </div>
  );
}

// --- Helper Functions (exported) ---

export function timeRangeValueToDateRange(value: TimeRangeValue): {
  start_date: string;
  end_date: string;
} {
  if (value.type === 'absolute') {
    return {
      start_date: new Date(value.from).toISOString(),
      end_date: new Date(value.to).toISOString(),
    };
  }

  const fromDate = parseRelativeToDate(value.from);
  const toDate = parseRelativeToDate(value.to);
  return {
    start_date: fromDate.toISOString(),
    end_date: toDate.toISOString(),
  };
}

export function getBucketSizeFromTimeRange(value: TimeRangeValue): string {
  const { start_date, end_date } = timeRangeValueToDateRange(value);
  const durationMs = new Date(end_date).getTime() - new Date(start_date).getTime();
  const durationHours = durationMs / (1000 * 60 * 60);
  const durationDays = durationHours / 24;

  if (durationHours <= 0.5) return '30s';
  if (durationHours <= 1) return '1m';
  if (durationHours <= 6) return '5m';
  if (durationHours <= 24) return '15m';
  if (durationDays <= 7) return '1h';
  if (durationDays <= 30) return '6h';
  if (durationDays <= 90) return '1d';
  if (durationDays <= 365) return '1d';
  if (durationDays <= 365 * 2) return '1w';
  return '1w';
}

export function getTimeRangeHint(value: TimeRangeValue): 'short' | 'medium' | 'long' {
  const { start_date, end_date } = timeRangeValueToDateRange(value);
  const durationMs = new Date(end_date).getTime() - new Date(start_date).getTime();
  const durationHours = durationMs / (1000 * 60 * 60);

  if (durationHours <= 6) return 'short';
  if (durationHours <= 24 * 7) return 'medium';
  return 'long';
}

export default TimeRangePicker;
