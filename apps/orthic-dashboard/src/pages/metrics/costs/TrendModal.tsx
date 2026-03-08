import { useState, useEffect } from 'react';
import {
  XAxis, YAxis, CartesianGrid,
  Tooltip as RechartsTooltip, ResponsiveContainer, Area, AreaChart,
  ReferenceLine,
} from 'recharts';
import { TrendingUp, TrendingDown, X } from 'lucide-react';
import { cn } from '@/lib/utils';
import { useTranslation } from 'react-i18next';
import {
  type TimeRange,
  type TrendModalData,
  TIME_RANGE_LABEL_KEYS,
  getAxisLabel,
  formatDollars,
} from './utils';

export function TrendModal({
  data,
  onClose,
  onTimeRangeChange,
}: {
  data: TrendModalData | null;
  onClose: () => void;
  onTimeRangeChange?: (timeRange: TimeRange) => void;
}) {
  const { t } = useTranslation();
  const [showComparison, setShowComparison] = useState(true);
  const [localTimeRange, setLocalTimeRange] = useState<TimeRange>(data?.timeRange ?? '7d');

  // Update local time range when data changes
  useEffect(() => {
    if (data?.timeRange) {
      setLocalTimeRange(data.timeRange);
    }
  }, [data?.timeRange]);

  // ESC key to close
  useEffect(() => {
    if (!data) return;
    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') onClose();
    };
    window.addEventListener('keydown', handleKeyDown);
    return () => window.removeEventListener('keydown', handleKeyDown);
  }, [data, onClose]);

  if (!data) return null;

  const { name, trend, prevTrend, color, changePct } = data;

  // Calculate stats for current period
  const max = Math.max(...trend);
  const min = Math.min(...trend);
  const avg = trend.reduce((a, b) => a + b, 0) / trend.length;
  const current = trend[trend.length - 1];
  const first = trend[0];
  const change = first !== 0 ? ((current - first) / first) * 100 : 0;
  const isUp = current > first;

  // Prepare chart data with dynamic labels (include prevTrend if showing comparison)
  const chartData = trend.map((value, idx) => ({
    label: getAxisLabel(localTimeRange, idx),
    value,
    prevValue: prevTrend && showComparison ? prevTrend[idx] : undefined,
    avg,
  }));

  // Gradient IDs
  const gradientId = `trend-gradient-${name.replace(/\s/g, '-')}`;
  const prevGradientId = `trend-gradient-prev-${name.replace(/\s/g, '-')}`;

  const handleTimeRangeSelect = (range: TimeRange) => {
    setLocalTimeRange(range);
    if (onTimeRangeChange) {
      onTimeRangeChange(range);
    }
  };

  const timeRangeOptions: TimeRange[] = ['15m', '1h', '6h', '24h', '7d', '30d'];

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/50 backdrop-blur-sm"
      onClick={onClose}
    >
      <div
        className="bg-white rounded-2xl shadow-2xl w-[90%] max-w-3xl max-h-[85vh] overflow-hidden"
        onClick={e => e.stopPropagation()}
      >
        {/* Header */}
        <div className="flex items-center justify-between p-4 border-b border-slate-200">
          <div className="flex items-center gap-3">
            <div
              className="w-3 h-3 rounded-full"
              style={{ backgroundColor: color }}
            />
            <h3 className="text-lg font-semibold text-slate-900">{name}</h3>
            <span className="text-sm text-slate-500">{t('costs.trend')}</span>
          </div>
          <button
            onClick={onClose}
            className="p-2 hover:bg-slate-100 rounded-lg transition-colors"
            title={t('common.close')}
          >
            <X className="w-5 h-5 text-slate-500" />
          </button>
        </div>

        {/* Controls Row - Time Range + Comparison Toggle */}
        <div className="flex items-center justify-between px-4 py-3 bg-slate-50 border-b border-slate-200">
          {/* Time Range Selector */}
          <div className="flex items-center gap-1">
            {timeRangeOptions.map((range) => (
              <button
                key={range}
                onClick={() => handleTimeRangeSelect(range)}
                className={cn(
                  "px-3 py-1.5 text-xs font-medium rounded-lg transition-colors",
                  localTimeRange === range
                    ? "bg-indigo-600 text-white"
                    : "bg-white text-slate-600 hover:bg-slate-100 border border-slate-200"
                )}
              >
                {t(TIME_RANGE_LABEL_KEYS[range])}
              </button>
            ))}
          </div>

          {/* Comparison Toggle */}
          <div className="flex items-center gap-2">
            <span className="text-xs text-slate-500">{t('costs.comparison')}</span>
            <button
              onClick={() => setShowComparison(!showComparison)}
              className={cn(
                "relative w-10 h-5 rounded-full transition-colors",
                showComparison ? "bg-indigo-600" : "bg-slate-300"
              )}
            >
              <div
                className={cn(
                  "absolute top-0.5 w-4 h-4 bg-white rounded-full shadow transition-transform",
                  showComparison ? "translate-x-5" : "translate-x-0.5"
                )}
              />
            </button>
          </div>
        </div>

        {/* Stats Row */}
        <div className="grid grid-cols-4 gap-4 p-4 border-b border-slate-100">
          <div className="text-center">
            <div className="text-xs text-slate-500 mb-1">{t('costs.current')}</div>
            <div className="text-lg font-bold text-slate-900">{formatDollars(current)}</div>
          </div>
          <div className="text-center">
            <div className="text-xs text-slate-500 mb-1">{t('costs.average')}</div>
            <div className="text-lg font-semibold text-slate-700">{formatDollars(avg)}</div>
          </div>
          <div className="text-center">
            <div className="text-xs text-slate-500 mb-1">{t('costs.highest')}</div>
            <div className="text-lg font-semibold text-rose-600">{formatDollars(max)}</div>
          </div>
          <div className="text-center">
            <div className="text-xs text-slate-500 mb-1">{t('costs.lowest')}</div>
            <div className="text-lg font-semibold text-emerald-600">{formatDollars(min)}</div>
          </div>
        </div>

        {/* Change indicator */}
        <div className="flex items-center justify-center gap-3 py-3 border-b border-slate-100">
          <span className="text-sm text-slate-500">{t(TIME_RANGE_LABEL_KEYS[localTimeRange])}{t('costs.change')}:</span>
          <div className={cn(
            "flex items-center gap-1 px-3 py-1 rounded-full text-sm font-medium",
            isUp ? "bg-rose-100 text-rose-700" : "bg-emerald-100 text-emerald-700"
          )}>
            {isUp ? (
              <TrendingUp className="w-4 h-4" />
            ) : (
              <TrendingDown className="w-4 h-4" />
            )}
            <span>{isUp ? '+' : ''}{change.toFixed(1)}%</span>
          </div>
          {showComparison && changePct !== undefined && (
            <>
              <span className="text-slate-300">|</span>
              <span className="text-sm text-slate-500">{t('costs.comparison')}:</span>
              <div className={cn(
                "flex items-center gap-1 px-3 py-1 rounded-full text-sm font-medium",
                changePct > 0 ? "bg-rose-100 text-rose-700" : "bg-emerald-100 text-emerald-700"
              )}>
                {changePct > 0 ? <TrendingUp className="w-3 h-3" /> : <TrendingDown className="w-3 h-3" />}
                {changePct > 0 ? '+' : ''}{changePct.toFixed(1)}%
              </div>
            </>
          )}
        </div>

        {/* Legend */}
        {showComparison && prevTrend && (
          <div className="flex items-center justify-center gap-6 py-2 border-b border-slate-100">
            <div className="flex items-center gap-2">
              <div className="w-3 h-0.5 rounded" style={{ backgroundColor: color }} />
              <span className="text-xs text-slate-600">{t('costs.currentPeriod')}</span>
            </div>
            <div className="flex items-center gap-2">
              <div className="w-3 h-0.5 rounded bg-slate-400" style={{ borderStyle: 'dashed' }} />
              <span className="text-xs text-slate-500">{t('costs.previousPeriod')} ({t('costs.comparison')})</span>
            </div>
          </div>
        )}

        {/* Chart */}
        <div className="p-4 h-[280px]">
          <ResponsiveContainer width="100%" height="100%">
            <AreaChart data={chartData} margin={{ top: 10, right: 30, left: 10, bottom: 10 }}>
              <defs>
                <linearGradient id={gradientId} x1="0" y1="0" x2="0" y2="1">
                  <stop offset="5%" stopColor={color} stopOpacity={0.3}/>
                  <stop offset="95%" stopColor={color} stopOpacity={0.05}/>
                </linearGradient>
                <linearGradient id={prevGradientId} x1="0" y1="0" x2="0" y2="1">
                  <stop offset="5%" stopColor="#94a3b8" stopOpacity={0.15}/>
                  <stop offset="95%" stopColor="#94a3b8" stopOpacity={0.02}/>
                </linearGradient>
              </defs>
              <CartesianGrid strokeDasharray="3 3" stroke="#e2e8f0" />
              <XAxis
                dataKey="label"
                tick={{ fontSize: 11, fill: '#64748b' }}
                axisLine={{ stroke: '#e2e8f0' }}
                tickLine={{ stroke: '#e2e8f0' }}
              />
              <YAxis
                tick={{ fontSize: 11, fill: '#64748b' }}
                axisLine={{ stroke: '#e2e8f0' }}
                tickLine={{ stroke: '#e2e8f0' }}
                tickFormatter={(v) => `$${v.toFixed(0)}`}
                domain={['dataMin - 5', 'dataMax + 5']}
              />
              <RechartsTooltip
                content={({ active, payload }) => {
                  if (!active || !payload?.[0]) return null;
                  const d = payload[0].payload;
                  const diff = d.prevValue !== undefined ? d.value - d.prevValue : null;
                  const diffPct = d.prevValue && d.prevValue !== 0 ? ((d.value - d.prevValue) / d.prevValue) * 100 : null;
                  return (
                    <div className="bg-slate-900 text-white px-3 py-2 rounded-lg shadow-lg text-sm min-w-[140px]">
                      <div className="font-medium text-slate-300 mb-1">{d.label}</div>
                      <div className="flex items-center justify-between gap-3">
                        <span className="text-slate-400">{t('costs.currentPeriod')}:</span>
                        <span className="font-bold" style={{ color }}>{formatDollars(d.value)}</span>
                      </div>
                      {d.prevValue !== undefined && (
                        <>
                          <div className="flex items-center justify-between gap-3">
                            <span className="text-slate-400">{t('costs.previousPeriod')}:</span>
                            <span className="text-slate-300">{formatDollars(d.prevValue)}</span>
                          </div>
                          {diff !== null && (
                            <div className="flex items-center justify-between gap-3 mt-1 pt-1 border-t border-slate-700">
                              <span className="text-slate-400">{t('costs.change')}:</span>
                              <span className={diff >= 0 ? 'text-rose-400' : 'text-emerald-400'}>
                                {diff >= 0 ? '+' : ''}{formatDollars(diff)} ({diffPct !== null ? (diffPct >= 0 ? '+' : '') + diffPct.toFixed(1) + '%' : ''})
                              </span>
                            </div>
                          )}
                        </>
                      )}
                    </div>
                  );
                }}
              />
              <ReferenceLine
                y={avg}
                stroke="#94a3b8"
                strokeDasharray="5 5"
                label={{ value: t('costs.average'), position: 'right', fill: '#94a3b8', fontSize: 10 }}
              />
              {/* Previous period line - render first so it's behind */}
              {showComparison && prevTrend && (
                <Area
                  type="monotone"
                  dataKey="prevValue"
                  stroke="#94a3b8"
                  strokeWidth={1.5}
                  strokeDasharray="4 4"
                  fill={`url(#${prevGradientId})`}
                  dot={false}
                  activeDot={{ r: 4, fill: '#94a3b8', strokeWidth: 2, stroke: '#fff' }}
                />
              )}
              {/* Current period line */}
              <Area
                type="monotone"
                dataKey="value"
                stroke={color}
                strokeWidth={2.5}
                fill={`url(#${gradientId})`}
                dot={{ r: 3, fill: color, strokeWidth: 2, stroke: '#fff' }}
                activeDot={{ r: 5, fill: color, strokeWidth: 2, stroke: '#fff' }}
              />
            </AreaChart>
          </ResponsiveContainer>
        </div>

        {/* Footer hint */}
        <div className="px-4 pb-3 text-center">
          <span className="text-xs text-slate-400">{t('costs.escOrClickToClose')}</span>
        </div>
      </div>
    </div>
  );
}
