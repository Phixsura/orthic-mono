import { useState, useRef, useEffect } from 'react';
import { useTranslation } from 'react-i18next';
import { Calendar, ChevronDown } from 'lucide-react';
import { cn } from '@/lib/utils';
import { getDateLocale, getTimezone } from '@/i18n';

// Preset time ranges
export type PresetRange = '1h' | '6h' | '24h' | '7d' | '30d' | '90d' | 'custom';

export interface TimeRange {
  start: Date;
  end: Date;
  preset: PresetRange;
}

export interface TimeRangeSelectorProps {
  value: TimeRange;
  onChange: (range: TimeRange) => void;
  className?: string;
  showPresets?: PresetRange[];
}

const DEFAULT_PRESETS: PresetRange[] = ['1h', '6h', '24h', '7d', '30d'];

// Translation keys for presets
const PRESET_LABEL_KEYS: Record<PresetRange, string> = {
  '1h': 'time.1hour',
  '6h': 'time.6hours',
  '24h': 'time.24hours',
  '7d': 'time.7days',
  '30d': 'time.30days',
  '90d': 'time.90days',
  'custom': 'time.custom',
};

const PRESET_SHORT_LABEL_KEYS: Record<PresetRange, string> = {
  '1h': 'time.1h',
  '6h': 'time.6h',
  '24h': 'time.24h',
  '7d': 'time.7d',
  '30d': 'time.30d',
  '90d': 'time.90d',
  'custom': 'time.custom',
};

export function createTimeRange(preset: PresetRange, customStart?: Date, customEnd?: Date): TimeRange {
  const end = new Date();
  const start = new Date();

  switch (preset) {
    case '1h':
      start.setHours(end.getHours() - 1);
      break;
    case '6h':
      start.setHours(end.getHours() - 6);
      break;
    case '24h':
      start.setDate(end.getDate() - 1);
      break;
    case '7d':
      start.setDate(end.getDate() - 7);
      break;
    case '30d':
      start.setDate(end.getDate() - 30);
      break;
    case '90d':
      start.setDate(end.getDate() - 90);
      break;
    case 'custom':
      return {
        start: customStart || start,
        end: customEnd || end,
        preset: 'custom',
      };
  }

  return { start, end, preset };
}

export function getDateRangeParams(range: TimeRange) {
  return {
    start_date: range.start.toISOString(),
    end_date: range.end.toISOString(),
  };
}

export function getGranularity(range: TimeRange): 'hour' | 'day' | 'week' | 'month' {
  const diffMs = range.end.getTime() - range.start.getTime();
  const diffDays = diffMs / (1000 * 60 * 60 * 24);

  if (diffDays <= 1) return 'hour';
  if (diffDays <= 14) return 'day';
  if (diffDays <= 60) return 'week';
  return 'month';
}

// Format date for datetime-local input (uses local time, not UTC)
function formatDateForInput(date: Date): string {
  const year = date.getFullYear();
  const month = String(date.getMonth() + 1).padStart(2, '0');
  const day = String(date.getDate()).padStart(2, '0');
  const hours = String(date.getHours()).padStart(2, '0');
  const minutes = String(date.getMinutes()).padStart(2, '0');
  return `${year}-${month}-${day}T${hours}:${minutes}`;
}

function formatDateDisplay(date: Date, locale: string): string {
  return date.toLocaleDateString(locale, {
    month: 'short',
    day: 'numeric',
    hour: '2-digit',
    minute: '2-digit',
    timeZone: getTimezone(),
  });
}

export function TimeRangeSelector({
  value,
  onChange,
  className,
  showPresets = DEFAULT_PRESETS,
}: TimeRangeSelectorProps) {
  const { t } = useTranslation();
  const [isOpen, setIsOpen] = useState(false);
  const [customStart, setCustomStart] = useState(formatDateForInput(value.start));
  const [customEnd, setCustomEnd] = useState(formatDateForInput(value.end));
  const dropdownRef = useRef<HTMLDivElement>(null);
  const locale = getDateLocale();

  // Close dropdown when clicking outside
  useEffect(() => {
    function handleClickOutside(event: MouseEvent) {
      if (dropdownRef.current && !dropdownRef.current.contains(event.target as Node)) {
        setIsOpen(false);
      }
    }
    document.addEventListener('mousedown', handleClickOutside);
    return () => document.removeEventListener('mousedown', handleClickOutside);
  }, []);

  const handlePresetClick = (preset: PresetRange) => {
    if (preset === 'custom') {
      // Keep dropdown open for custom selection
      return;
    }
    onChange(createTimeRange(preset));
    setIsOpen(false);
  };

  const handleCustomApply = () => {
    const start = new Date(customStart);
    const end = new Date(customEnd);
    if (start < end) {
      onChange(createTimeRange('custom', start, end));
      setIsOpen(false);
    }
  };

  const displayLabel = value.preset === 'custom'
    ? `${formatDateDisplay(value.start, locale)} - ${formatDateDisplay(value.end, locale)}`
    : t(PRESET_SHORT_LABEL_KEYS[value.preset]);

  return (
    <div className={cn('relative', className)} ref={dropdownRef}>
      {/* Quick preset buttons */}
      <div className="flex items-center gap-1 rounded-lg border border-slate-200 bg-white p-1 shadow-sm">
        {showPresets.map((preset) => (
          <button
            key={preset}
            onClick={() => handlePresetClick(preset)}
            className={cn(
              'rounded-md px-3 py-1.5 text-sm font-medium transition-colors',
              value.preset === preset
                ? 'bg-indigo-500 text-white shadow-sm'
                : 'text-slate-600 hover:bg-slate-100 hover:text-slate-900'
            )}
          >
            {t(PRESET_SHORT_LABEL_KEYS[preset])}
          </button>
        ))}

        {/* Custom date picker toggle */}
        <button
          onClick={() => setIsOpen(!isOpen)}
          className={cn(
            'flex items-center gap-1.5 rounded-md px-3 py-1.5 text-sm font-medium transition-colors',
            value.preset === 'custom'
              ? 'bg-indigo-500 text-white shadow-sm'
              : 'text-slate-600 hover:bg-slate-100 hover:text-slate-900'
          )}
        >
          <Calendar className="h-4 w-4" />
          {value.preset === 'custom' && (
            <span className="max-w-[200px] truncate">{displayLabel}</span>
          )}
          <ChevronDown className={cn('h-3.5 w-3.5 transition-transform', isOpen && 'rotate-180')} />
        </button>
      </div>

      {/* Dropdown for custom date selection */}
      {isOpen && (
        <div className="absolute right-0 top-full z-50 mt-2 w-80 rounded-xl border border-slate-200 bg-white p-4 shadow-xl">
          <h4 className="mb-3 text-sm font-medium text-slate-900">{t('time.customRange')}</h4>

          <div className="space-y-3">
            <div>
              <label className="mb-1 block text-xs text-slate-500">{t('time.startTime')}</label>
              <input
                type="datetime-local"
                value={customStart}
                onChange={(e) => setCustomStart(e.target.value)}
                className="w-full rounded-lg border border-slate-200 bg-white px-3 py-2 text-sm text-slate-900 focus:border-indigo-500 focus:outline-none focus:ring-2 focus:ring-indigo-500/20"
              />
            </div>

            <div>
              <label className="mb-1 block text-xs text-slate-500">{t('time.endTime')}</label>
              <input
                type="datetime-local"
                value={customEnd}
                onChange={(e) => setCustomEnd(e.target.value)}
                className="w-full rounded-lg border border-slate-200 bg-white px-3 py-2 text-sm text-slate-900 focus:border-indigo-500 focus:outline-none focus:ring-2 focus:ring-indigo-500/20"
              />
            </div>

            {/* Quick presets in dropdown */}
            <div className="border-t border-slate-200 pt-3">
              <label className="mb-2 block text-xs text-slate-500">{t('time.quickSelect')}</label>
              <div className="flex flex-wrap gap-2">
                {['1h', '6h', '24h', '7d', '30d', '90d'].map((preset) => (
                  <button
                    key={preset}
                    onClick={() => {
                      const range = createTimeRange(preset as PresetRange);
                      setCustomStart(formatDateForInput(range.start));
                      setCustomEnd(formatDateForInput(range.end));
                    }}
                    className="rounded-md bg-slate-100 px-2 py-1 text-xs text-slate-600 hover:bg-slate-200"
                  >
                    {t(PRESET_LABEL_KEYS[preset as PresetRange])}
                  </button>
                ))}
              </div>
            </div>

            <div className="flex justify-end gap-2 border-t border-slate-200 pt-3">
              <button
                onClick={() => setIsOpen(false)}
                className="rounded-lg px-3 py-1.5 text-sm text-slate-500 hover:bg-slate-100 hover:text-slate-700"
              >
                {t('common.cancel')}
              </button>
              <button
                onClick={handleCustomApply}
                className="rounded-lg bg-indigo-500 px-3 py-1.5 text-sm font-medium text-white hover:bg-indigo-600"
              >
                {t('common.apply')}
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}

// Simple preset-only selector (for compact spaces)
export function TimeRangePresets({
  value,
  onChange,
  presets = DEFAULT_PRESETS,
  className,
}: {
  value: PresetRange;
  onChange: (preset: PresetRange) => void;
  presets?: PresetRange[];
  className?: string;
}) {
  const { t } = useTranslation();

  return (
    <div className={cn('flex items-center gap-1 rounded-lg border border-slate-200 bg-white p-1 shadow-sm', className)}>
      {presets.map((preset) => (
        <button
          key={preset}
          onClick={() => onChange(preset)}
          className={cn(
            'rounded-md px-3 py-1.5 text-sm font-medium transition-colors',
            value === preset
              ? 'bg-indigo-500 text-white shadow-sm'
              : 'text-slate-600 hover:bg-slate-100 hover:text-slate-900'
          )}
        >
          {t(PRESET_SHORT_LABEL_KEYS[preset])}
        </button>
      ))}
    </div>
  );
}
