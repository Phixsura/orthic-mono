import { useState, useRef, useEffect } from 'react';
import { Calendar, ChevronDown } from 'lucide-react';
import { cn } from '@/lib/utils';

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

const PRESET_LABELS: Record<PresetRange, string> = {
  '1h': '1 小时',
  '6h': '6 小时',
  '24h': '24 小时',
  '7d': '7 天',
  '30d': '30 天',
  '90d': '90 天',
  'custom': '自定义',
};

const PRESET_SHORT_LABELS: Record<PresetRange, string> = {
  '1h': '1H',
  '6h': '6H',
  '24h': '24H',
  '7d': '7D',
  '30d': '30D',
  '90d': '90D',
  'custom': '自定义',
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

function formatDateForInput(date: Date): string {
  return date.toISOString().slice(0, 16);
}

function formatDateDisplay(date: Date): string {
  return date.toLocaleDateString('zh-CN', {
    month: 'short',
    day: 'numeric',
    hour: '2-digit',
    minute: '2-digit',
  });
}

export function TimeRangeSelector({
  value,
  onChange,
  className,
  showPresets = DEFAULT_PRESETS,
}: TimeRangeSelectorProps) {
  const [isOpen, setIsOpen] = useState(false);
  const [customStart, setCustomStart] = useState(formatDateForInput(value.start));
  const [customEnd, setCustomEnd] = useState(formatDateForInput(value.end));
  const dropdownRef = useRef<HTMLDivElement>(null);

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
    ? `${formatDateDisplay(value.start)} - ${formatDateDisplay(value.end)}`
    : PRESET_SHORT_LABELS[value.preset];

  return (
    <div className={cn('relative', className)} ref={dropdownRef}>
      {/* Quick preset buttons */}
      <div className="flex items-center gap-1 rounded-lg border border-gray-200 bg-white p-1 dark:border-gray-700 dark:bg-gray-800">
        {showPresets.map((preset) => (
          <button
            key={preset}
            onClick={() => handlePresetClick(preset)}
            className={cn(
              'rounded-md px-3 py-1.5 text-sm font-medium transition-colors',
              value.preset === preset
                ? 'bg-primary-500 text-white'
                : 'text-gray-600 hover:bg-gray-100 dark:text-gray-400 dark:hover:bg-gray-700'
            )}
          >
            {PRESET_SHORT_LABELS[preset]}
          </button>
        ))}

        {/* Custom date picker toggle */}
        <button
          onClick={() => setIsOpen(!isOpen)}
          className={cn(
            'flex items-center gap-1.5 rounded-md px-3 py-1.5 text-sm font-medium transition-colors',
            value.preset === 'custom'
              ? 'bg-primary-500 text-white'
              : 'text-gray-600 hover:bg-gray-100 dark:text-gray-400 dark:hover:bg-gray-700'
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
        <div className="absolute right-0 top-full z-50 mt-2 w-80 rounded-lg border border-gray-200 bg-white p-4 shadow-lg dark:border-gray-700 dark:bg-gray-800">
          <h4 className="mb-3 text-sm font-medium text-gray-900 dark:text-white">自定义时间范围</h4>

          <div className="space-y-3">
            <div>
              <label className="mb-1 block text-xs text-gray-500 dark:text-gray-400">开始时间</label>
              <input
                type="datetime-local"
                value={customStart}
                onChange={(e) => setCustomStart(e.target.value)}
                className="w-full rounded-md border border-gray-300 bg-white px-3 py-2 text-sm focus:border-primary-500 focus:outline-none focus:ring-1 focus:ring-primary-500 dark:border-gray-600 dark:bg-gray-700 dark:text-white"
              />
            </div>

            <div>
              <label className="mb-1 block text-xs text-gray-500 dark:text-gray-400">结束时间</label>
              <input
                type="datetime-local"
                value={customEnd}
                onChange={(e) => setCustomEnd(e.target.value)}
                className="w-full rounded-md border border-gray-300 bg-white px-3 py-2 text-sm focus:border-primary-500 focus:outline-none focus:ring-1 focus:ring-primary-500 dark:border-gray-600 dark:bg-gray-700 dark:text-white"
              />
            </div>

            {/* Quick presets in dropdown */}
            <div className="border-t border-gray-200 pt-3 dark:border-gray-700">
              <label className="mb-2 block text-xs text-gray-500 dark:text-gray-400">快速选择</label>
              <div className="flex flex-wrap gap-2">
                {['1h', '6h', '24h', '7d', '30d', '90d'].map((preset) => (
                  <button
                    key={preset}
                    onClick={() => {
                      const range = createTimeRange(preset as PresetRange);
                      setCustomStart(formatDateForInput(range.start));
                      setCustomEnd(formatDateForInput(range.end));
                    }}
                    className="rounded-md bg-gray-100 px-2 py-1 text-xs text-gray-600 hover:bg-gray-200 dark:bg-gray-700 dark:text-gray-300 dark:hover:bg-gray-600"
                  >
                    {PRESET_LABELS[preset as PresetRange]}
                  </button>
                ))}
              </div>
            </div>

            <div className="flex justify-end gap-2 border-t border-gray-200 pt-3 dark:border-gray-700">
              <button
                onClick={() => setIsOpen(false)}
                className="rounded-md px-3 py-1.5 text-sm text-gray-600 hover:bg-gray-100 dark:text-gray-400 dark:hover:bg-gray-700"
              >
                取消
              </button>
              <button
                onClick={handleCustomApply}
                className="rounded-md bg-primary-500 px-3 py-1.5 text-sm font-medium text-white hover:bg-primary-600"
              >
                应用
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
  return (
    <div className={cn('flex items-center gap-1 rounded-lg border border-gray-200 bg-white p-1 dark:border-gray-700 dark:bg-gray-800', className)}>
      {presets.map((preset) => (
        <button
          key={preset}
          onClick={() => onChange(preset)}
          className={cn(
            'rounded-md px-3 py-1.5 text-sm font-medium transition-colors',
            value === preset
              ? 'bg-primary-500 text-white'
              : 'text-gray-600 hover:bg-gray-100 dark:text-gray-400 dark:hover:bg-gray-700'
          )}
        >
          {PRESET_SHORT_LABELS[preset]}
        </button>
      ))}
    </div>
  );
}
