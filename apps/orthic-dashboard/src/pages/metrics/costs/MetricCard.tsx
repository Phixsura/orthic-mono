import React from 'react';
import { TrendingUp, TrendingDown, Minus } from 'lucide-react';
import { cn } from '@/lib/utils';

export function MetricCard({
  title,
  value,
  subtitle,
  icon: Icon,
  trend,
  trendValue,
  loading = false,
  variant = 'default',
}: {
  title: string;
  value: string | number;
  subtitle?: string;
  icon: React.ElementType;
  trend?: 'up' | 'down' | 'neutral';
  trendValue?: string;
  loading?: boolean;
  variant?: 'default' | 'success' | 'error' | 'warning';
}) {
  const variantStyles = {
    default: 'text-slate-900',
    success: 'text-emerald-600',
    error: 'text-rose-600',
    warning: 'text-amber-600',
  };

  const TrendIcon = trend === 'up' ? TrendingUp : trend === 'down' ? TrendingDown : Minus;

  return (
    <div className="bg-white rounded-xl border border-slate-200 p-4 hover:shadow-md transition-shadow">
      <div className="flex items-center justify-between mb-2">
        <div className="flex items-center gap-2 text-slate-500 text-xs">
          <Icon className="w-4 h-4" />
          <span>{title}</span>
        </div>
        {trend && (
          <div className={cn(
            "flex items-center gap-1 text-xs",
            trend === 'up' ? 'text-emerald-600' : trend === 'down' ? 'text-rose-600' : 'text-slate-500'
          )}>
            <TrendIcon className="w-3 h-3" />
            {trendValue && <span>{trendValue}</span>}
          </div>
        )}
      </div>
      {loading ? (
        <div className="h-8 w-24 bg-slate-200 rounded animate-pulse" />
      ) : (
        <div className={cn("text-2xl font-bold", variantStyles[variant])}>
          {value}
        </div>
      )}
      {subtitle && (
        <div className="text-xs text-slate-500 mt-1">{subtitle}</div>
      )}
    </div>
  );
}
