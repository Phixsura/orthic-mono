import React from 'react';
import {
  ChevronDown, ChevronRight, AlertTriangle,
  ArrowUpRight, ArrowDownRight, Minus, Maximize2,
} from 'lucide-react';
import { cn } from '@/lib/utils';
import { formatDollars } from './utils';
import { Sparkline } from './Sparkline';

export function EnhancedItemRow({
  rank,
  name,
  cost,
  percentage,
  color,
  changePct,
  trend,
  isAnomaly,
  isExpanded,
  onToggle,
  onTrendClick,
  children,
}: {
  rank: number;
  name: string;
  cost: number;
  percentage: number;
  color: string;
  changePct?: number;
  trend?: number[];
  isAnomaly?: boolean;
  isExpanded?: boolean;
  onToggle?: () => void;
  onTrendClick?: () => void;
  children?: React.ReactNode;
}) {
  const hasChildren = !!children;

  return (
    <div className={cn(
      "border-b border-slate-100 last:border-0",
      isAnomaly && "bg-rose-50/50"
    )}>
      <div
        className={cn(
          "flex items-center gap-2 py-2 px-1",
          hasChildren && "cursor-pointer hover:bg-slate-50 transition-colors"
        )}
        onClick={hasChildren ? onToggle : undefined}
      >
        {/* Expand arrow */}
        {hasChildren && (
          <div className="w-4 flex-shrink-0">
            {isExpanded ? (
              <ChevronDown className="w-3 h-3 text-slate-400" />
            ) : (
              <ChevronRight className="w-3 h-3 text-slate-400" />
            )}
          </div>
        )}

        {/* Rank */}
        <div
          className={cn(
            "w-5 h-5 rounded-full flex items-center justify-center text-xs font-bold text-white flex-shrink-0",
            isAnomaly && "ring-2 ring-rose-400 ring-offset-1"
          )}
          style={{ backgroundColor: color }}
        >
          {rank}
        </div>

        {/* Name + progress bar */}
        <div className="flex-1 min-w-0">
          <div className="flex items-center gap-1.5">
            <span className="text-sm font-medium text-slate-700 truncate">{name}</span>
            {isAnomaly && (
              <AlertTriangle className="w-3 h-3 text-rose-500 flex-shrink-0" />
            )}
          </div>
          <div className="w-full bg-slate-100 rounded-full h-1 mt-1">
            <div
              className="h-1 rounded-full transition-all"
              style={{ width: `${Math.min(percentage, 100)}%`, backgroundColor: color }}
            />
          </div>
        </div>

        {/* Sparkline trend chart (clickable to enlarge) */}
        {trend && trend.length > 0 && (
          <div className="flex-shrink-0 hidden sm:flex items-center gap-1">
            <Sparkline data={trend} color={color} onClick={onTrendClick} />
            {onTrendClick && (
              <Maximize2 className="w-3 h-3 text-slate-400 hover:text-slate-600 cursor-pointer" onClick={(e) => { e.stopPropagation(); onTrendClick(); }} />
            )}
          </div>
        )}

        {/* Period-over-period change */}
        {changePct !== undefined && (
          <div className={cn(
            "flex items-center gap-0.5 text-xs font-medium w-14 justify-end flex-shrink-0",
            changePct > 0 ? 'text-rose-600' : changePct < 0 ? 'text-emerald-600' : 'text-slate-500'
          )}>
            {changePct > 0 ? (
              <ArrowUpRight className="w-3 h-3" />
            ) : changePct < 0 ? (
              <ArrowDownRight className="w-3 h-3" />
            ) : (
              <Minus className="w-3 h-3" />
            )}
            <span>{Math.abs(changePct).toFixed(0)}%</span>
          </div>
        )}

        {/* Cost + share */}
        <div className="text-right flex-shrink-0 w-20">
          <div className="text-sm font-semibold text-slate-900">{formatDollars(cost)}</div>
          <div className="text-xs text-slate-500">{percentage.toFixed(1)}%</div>
        </div>
      </div>

      {/* Expanded content (cross-analysis) */}
      {hasChildren && isExpanded && (
        <div className="pl-8 pr-2 pb-2 bg-slate-50/50">
          {children}
        </div>
      )}
    </div>
  );
}
