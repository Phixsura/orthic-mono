import { useState, useRef, useEffect } from 'react';
import { TrendingUp, TrendingDown, Minus, Zap } from 'lucide-react';
import { cn } from '@/lib/utils';
import { getDateLocale } from '@/i18n';
import { useTranslation } from 'react-i18next';

// ============================================
// Types
// ============================================

interface ComparisonData {
  label: string;        // e.g., "vs yesterday", "vs last week"
  value: number;
  percent: number;      // Change percentage
  direction: 'up' | 'down' | 'neutral';
}

interface SparklineData {
  values: number[];     // Array of values for the sparkline
}

interface StatValueProps {
  value: number;
  format?: 'number' | 'cost' | 'percent';
  precision?: number;
  className?: string;
  size?: 'sm' | 'md' | 'lg' | 'xl' | '2xl' | '3xl';
  // Trend & comparison
  comparisons?: ComparisonData[];
  trend?: ComparisonData;  // Main trend to show inline
  // Sparkline
  sparkline?: SparklineData;
  sparklineColor?: string;
  // Extra info
  peakValue?: number;
  peakTime?: string;
  unit?: string;  // e.g., "requests", "tokens"
  // Loading
  loading?: boolean;
}

// ============================================
// Utility Functions
// ============================================

function formatCompact(n: number, format: 'number' | 'cost' | 'percent'): string {
  if (format === 'percent') {
    return `${n.toFixed(1)}%`;
  }

  const prefix = format === 'cost' ? '$' : '';
  const absN = Math.abs(n);

  if (absN >= 1_000_000_000) return `${prefix}${(n / 1_000_000_000).toFixed(1)}B`;
  if (absN >= 1_000_000) return `${prefix}${(n / 1_000_000).toFixed(1)}M`;
  if (absN >= 10_000) return `${prefix}${(n / 1_000).toFixed(0)}K`;
  if (absN >= 1_000) return `${prefix}${(n / 1_000).toFixed(1)}K`;

  if (format === 'cost') {
    if (absN >= 1) return `${prefix}${n.toFixed(2)}`;
    if (absN >= 0.01) return `${prefix}${n.toFixed(3)}`;
    return `${prefix}${n.toFixed(4)}`;
  }

  return `${prefix}${Math.round(n).toLocaleString()}`;
}

function formatFull(n: number, format: 'number' | 'cost' | 'percent', precision?: number): string {
  if (format === 'percent') {
    return `${n.toFixed(precision ?? 2)}%`;
  }

  const prefix = format === 'cost' ? '$' : '';

  if (format === 'cost') {
    return `${prefix}${n.toLocaleString(getDateLocale(), {
      minimumFractionDigits: 2,
      maximumFractionDigits: precision ?? 6
    })}`;
  }

  return n.toLocaleString(getDateLocale());
}

// ============================================
// Sparkline Component
// ============================================

function Sparkline({
  values,
  color = '#6366F1',
  width = 60,
  height = 20
}: {
  values: number[];
  color?: string;
  width?: number;
  height?: number;
}) {
  if (!values || values.length < 2) return null;

  const min = Math.min(...values);
  const max = Math.max(...values);
  const range = max - min || 1;

  const points = values.map((v, i) => {
    const x = (i / (values.length - 1)) * width;
    const y = height - ((v - min) / range) * (height - 4) - 2;
    return `${x},${y}`;
  }).join(' ');

  // Determine trend color
  const isUp = values[values.length - 1] > values[0];
  const strokeColor = color || (isUp ? '#10B981' : '#EF4444');

  return (
    <svg width={width} height={height} className="overflow-visible">
      <defs>
        <linearGradient id={`sparkGrad-${color}`} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0%" stopColor={strokeColor} stopOpacity="0.3" />
          <stop offset="100%" stopColor={strokeColor} stopOpacity="0" />
        </linearGradient>
      </defs>
      {/* Area fill */}
      <polygon
        points={`0,${height} ${points} ${width},${height}`}
        fill={`url(#sparkGrad-${color})`}
      />
      {/* Line */}
      <polyline
        points={points}
        fill="none"
        stroke={strokeColor}
        strokeWidth="1.5"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
      {/* End dot */}
      <circle
        cx={width}
        cy={height - ((values[values.length - 1] - min) / range) * (height - 4) - 2}
        r="2"
        fill={strokeColor}
      />
    </svg>
  );
}

// ============================================
// Animated Number Hook
// ============================================

function useAnimatedNumber(value: number, duration: number = 500): number {
  const [displayValue, setDisplayValue] = useState(0);
  const previousValue = useRef(0);
  const isFirstRender = useRef(true);
  const animationRef = useRef<number>();

  useEffect(() => {
    // Cancel any ongoing animation
    if (animationRef.current) {
      cancelAnimationFrame(animationRef.current);
    }

    const startValue = previousValue.current;
    const endValue = value;
    const startTime = performance.now();

    // Skip animation if value hasn't changed (but not on first real value)
    if (startValue === endValue && !isFirstRender.current) {
      return;
    }

    // For first render or when value is 0, just set directly
    if (isFirstRender.current && value === 0) {
      setDisplayValue(0);
      previousValue.current = 0;
      return;
    }

    isFirstRender.current = false;

    const animate = (currentTime: number) => {
      const elapsed = currentTime - startTime;
      const progress = Math.min(elapsed / duration, 1);

      // Easing function (ease-out cubic)
      const eased = 1 - Math.pow(1 - progress, 3);

      const current = startValue + (endValue - startValue) * eased;
      setDisplayValue(current);

      if (progress < 1) {
        animationRef.current = requestAnimationFrame(animate);
      } else {
        previousValue.current = endValue;
        setDisplayValue(endValue); // Ensure exact final value
      }
    };

    animationRef.current = requestAnimationFrame(animate);

    return () => {
      if (animationRef.current) {
        cancelAnimationFrame(animationRef.current);
      }
    };
  }, [value, duration]);

  return displayValue;
}

// ============================================
// Skeleton Loading Component
// ============================================

function StatSkeleton({ size }: { size: string }) {
  const widthClass = {
    sm: 'w-12',
    md: 'w-16',
    lg: 'w-20',
    xl: 'w-24',
    '2xl': 'w-28',
    '3xl': 'w-32',
  }[size] || 'w-20';

  const heightClass = {
    sm: 'h-4',
    md: 'h-5',
    lg: 'h-6',
    xl: 'h-7',
    '2xl': 'h-8',
    '3xl': 'h-9',
  }[size] || 'h-6';

  return (
    <div className="flex items-center gap-2">
      <div className={cn(
        'animate-pulse bg-gradient-to-r from-slate-200 via-slate-100 to-slate-200 bg-[length:200%_100%] rounded',
        widthClass,
        heightClass
      )} style={{ animation: 'shimmer 1.5s infinite' }} />
      <div className="animate-pulse bg-slate-200 rounded w-12 h-4" />
    </div>
  );
}

// ============================================
// Main StatValue Component
// ============================================

const sizeClasses = {
  sm: 'text-sm',
  md: 'text-base',
  lg: 'text-lg',
  xl: 'text-xl',
  '2xl': 'text-2xl',
  '3xl': 'text-3xl',
};

export function StatValue({
  value,
  format = 'number',
  precision,
  className,
  size = 'xl',
  comparisons,
  trend,
  sparkline,
  sparklineColor,
  peakValue,
  peakTime,
  unit,
  loading = false,
}: StatValueProps) {
  const { t } = useTranslation();
  const [isHovered, setIsHovered] = useState(false);
  const [tooltipPosition, setTooltipPosition] = useState<'top' | 'bottom'>('bottom');
  const containerRef = useRef<HTMLSpanElement>(null);

  // Animated value
  const animatedValue = useAnimatedNumber(value);
  const compactValue = formatCompact(animatedValue, format);
  const fullValue = formatFull(value, format, precision);

  // Determine tooltip position
  useEffect(() => {
    if (isHovered && containerRef.current) {
      const rect = containerRef.current.getBoundingClientRect();
      const spaceBelow = window.innerHeight - rect.bottom;
      setTooltipPosition(spaceBelow < 200 ? 'top' : 'bottom');
    }
  }, [isHovered]);

  // Loading state
  if (loading) {
    return <StatSkeleton size={size} />;
  }

  return (
    <span
      ref={containerRef}
      className={cn('relative inline-flex items-center gap-2 cursor-default', className)}
      onMouseEnter={() => setIsHovered(true)}
      onMouseLeave={() => setIsHovered(false)}
    >
      {/* Main Value */}
      <span className={cn('font-bold tabular-nums transition-all duration-300', sizeClasses[size])}>
        {compactValue}
      </span>

      {/* Sparkline */}
      {sparkline && sparkline.values.length > 1 && (
        <Sparkline values={sparkline.values} color={sparklineColor} />
      )}

      {/* Inline Trend Indicator */}
      {trend && (
        <span className={cn(
          'inline-flex items-center gap-0.5 text-xs font-semibold px-1.5 py-0.5 rounded-full',
          trend.direction === 'up' ? 'bg-emerald-50 text-emerald-600' :
          trend.direction === 'down' ? 'bg-rose-50 text-rose-600' :
          'bg-slate-100 text-slate-500'
        )}>
          {trend.direction === 'up' ? (
            <TrendingUp className="w-3 h-3" />
          ) : trend.direction === 'down' ? (
            <TrendingDown className="w-3 h-3" />
          ) : (
            <Minus className="w-3 h-3" />
          )}
          <span>{trend.percent.toFixed(1)}%</span>
        </span>
      )}

      {/* Rich Tooltip */}
      {isHovered && (
        <div
          className={cn(
            'absolute z-50 min-w-[200px] p-0 rounded-xl shadow-2xl',
            'bg-white/95 backdrop-blur-xl border border-slate-200/50',
            'animate-in fade-in-0 zoom-in-95 duration-150',
            tooltipPosition === 'bottom'
              ? 'top-full mt-2 left-1/2 -translate-x-1/2'
              : 'bottom-full mb-2 left-1/2 -translate-x-1/2'
          )}
        >
          {/* Arrow */}
          <div
            className={cn(
              'absolute left-1/2 -translate-x-1/2 w-3 h-3 bg-white/95 border-slate-200/50 rotate-45',
              tooltipPosition === 'bottom'
                ? '-top-1.5 border-l border-t'
                : '-bottom-1.5 border-r border-b'
            )}
          />

          {/* Content */}
          <div className="relative p-4">
            {/* Main Value */}
            <div className="flex items-baseline gap-2 mb-3">
              <span className="text-2xl font-bold text-slate-900 tabular-nums">
                {fullValue}
              </span>
              {unit && (
                <span className="text-sm text-slate-500">{unit}</span>
              )}
            </div>

            {/* Comparisons */}
            {comparisons && comparisons.length > 0 && (
              <div className="space-y-2 pt-3 border-t border-slate-100">
                {comparisons.map((comp) => (
                  <div key={comp.label} className="flex items-center justify-between text-sm">
                    <span className="text-slate-500">{comp.label}</span>
                    <div className="flex items-center gap-2">
                      <span className="text-slate-700 tabular-nums">
                        {formatCompact(comp.value, format)}
                      </span>
                      <span className={cn(
                        'inline-flex items-center gap-0.5 text-xs font-medium',
                        comp.direction === 'up' ? 'text-emerald-600' :
                        comp.direction === 'down' ? 'text-rose-600' :
                        'text-slate-400'
                      )}>
                        {comp.direction === 'up' ? (
                          <TrendingUp className="w-3 h-3" />
                        ) : comp.direction === 'down' ? (
                          <TrendingDown className="w-3 h-3" />
                        ) : (
                          <Minus className="w-3 h-3" />
                        )}
                        {comp.percent.toFixed(1)}%
                      </span>
                    </div>
                  </div>
                ))}
              </div>
            )}

            {/* Peak Value */}
            {peakValue !== undefined && (
              <div className="flex items-center gap-2 mt-3 pt-3 border-t border-slate-100">
                <Zap className="w-3.5 h-3.5 text-amber-500" />
                <span className="text-xs text-slate-500">{t('common.peak')}</span>
                <span className="text-xs font-medium text-slate-700 tabular-nums">
                  {formatCompact(peakValue, format)}
                </span>
                {peakTime && (
                  <span className="text-xs text-slate-400">({peakTime})</span>
                )}
              </div>
            )}

            {/* Sparkline in Tooltip (larger) */}
            {sparkline && sparkline.values.length > 1 && (
              <div className="mt-3 pt-3 border-t border-slate-100">
                <div className="text-xs text-slate-500 mb-2">{t('common.trend')}</div>
                <Sparkline
                  values={sparkline.values}
                  color={sparklineColor}
                  width={180}
                  height={40}
                />
              </div>
            )}
          </div>
        </div>
      )}
    </span>
  );
}

// ============================================
// Simple CompactNumber Component
// ============================================

export function CompactNumber({
  value,
  format = 'number',
  precision,
  className,
  animated = true,
}: {
  value: number;
  format?: 'number' | 'cost' | 'percent';
  precision?: number;
  className?: string;
  animated?: boolean;
}) {
  const [isHovered, setIsHovered] = useState(false);
  const animatedValue = useAnimatedNumber(animated ? value : value, animated ? 300 : 0);

  const compactValue = formatCompact(animated ? animatedValue : value, format);
  const fullValue = formatFull(value, format, precision);

  return (
    <span
      className={cn('relative inline-block cursor-default', className)}
      onMouseEnter={() => setIsHovered(true)}
      onMouseLeave={() => setIsHovered(false)}
    >
      <span className="tabular-nums">{compactValue}</span>

      {isHovered && (
        <span className={cn(
          'absolute z-50 left-1/2 -translate-x-1/2 top-full mt-1',
          'px-2.5 py-1.5 bg-slate-900 text-white text-xs rounded-lg shadow-xl',
          'whitespace-nowrap tabular-nums font-medium',
          'animate-in fade-in-0 zoom-in-95 duration-100'
        )}>
          {fullValue}
          <span className="absolute left-1/2 -translate-x-1/2 -top-1 w-2 h-2 bg-slate-900 rotate-45" />
        </span>
      )}
    </span>
  );
}

// ============================================
// CSS for shimmer animation (add to globals.css)
// ============================================
// @keyframes shimmer {
//   0% { background-position: 200% 0; }
//   100% { background-position: -200% 0; }
// }
