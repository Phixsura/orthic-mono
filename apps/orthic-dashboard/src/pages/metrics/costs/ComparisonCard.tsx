import { ArrowUpRight, ArrowDownRight } from 'lucide-react';
import { cn } from '@/lib/utils';
import { useTranslation } from 'react-i18next';
import { formatDollars } from './utils';

export function ComparisonCard({
  title,
  current,
  previous,
  loading = false,
}: {
  title: string;
  current: number;
  previous: number;
  loading?: boolean;
}) {
  const { t } = useTranslation();
  const hasGrowthFromZero = previous === 0 && current > 0;
  const change = previous > 0 ? ((current - previous) / previous) * 100 : 0;
  const isUp = change > 0 || hasGrowthFromZero;
  const isDown = change < 0;

  return (
    <div className="bg-white rounded-xl border border-slate-200 p-4">
      <div className="text-xs text-slate-500 mb-2">{title}</div>
      {loading ? (
        <div className="h-8 w-24 bg-slate-200 rounded animate-pulse" />
      ) : (
        <>
          <div className="text-xl font-bold text-slate-900">{formatDollars(current)}</div>
          <div className="flex items-center gap-2 mt-2">
            <span className="text-xs text-slate-500">vs {t('costs.previousPeriod')} {formatDollars(previous)}</span>
            <span className={cn(
              "flex items-center text-xs font-medium",
              isUp ? 'text-rose-600' : isDown ? 'text-emerald-600' : 'text-slate-500'
            )}>
              {isUp ? <ArrowUpRight className="w-3 h-3" /> : isDown ? <ArrowDownRight className="w-3 h-3" /> : null}
              {hasGrowthFromZero ? t('costs.newLabel', 'New') : `${Math.abs(change).toFixed(1)}%`}
            </span>
          </div>
        </>
      )}
    </div>
  );
}
