import { memo } from 'react';
import { useTranslation } from 'react-i18next';
import type { ChatLog } from '@/api/console';

interface HandlerTiming {
  phase: string;
  step: string;
  handler: string;
  duration_us: number;
  status: string;
  parallel: boolean;
}

interface LifecycleTiming {
  pipeline_ms?: number;
  provider_request_ms?: number;
  post_response_ms?: number;
  total_ms?: number;
}

function fmt(val: number | undefined | null, unit: string): string {
  if (val === undefined || val === null) return '-';
  if (unit === 'us') {
    return val >= 1000 ? `${(val / 1000).toFixed(1)}ms` : `${val}us`;
  }
  if (unit === 'ms') return `${val}ms`;
  if (unit === 'usd') return val < 0.01 ? `$${val.toFixed(6)}` : `$${val.toFixed(4)}`;
  return String(val);
}

function delta(a: number | undefined | null, b: number | undefined | null): { value: number; pct: number } | null {
  if (a == null || b == null) return null;
  const diff = b - a;
  const pct = a !== 0 ? (diff / a) * 100 : diff !== 0 ? 100 : 0;
  return { value: diff, pct };
}

function deltaColor(d: { value: number; pct: number } | null, lowerIsBetter = true): string {
  if (!d || Math.abs(d.pct) < 1) return 'text-slate-400';
  const isBetter = lowerIsBetter ? d.value < 0 : d.value > 0;
  return isBetter ? 'text-emerald-600' : 'text-rose-600';
}

function deltaLabel(d: { value: number; pct: number } | null, unit: string): string {
  if (!d) return '-';
  const sign = d.value > 0 ? '+' : '';
  if (unit === 'us') {
    const v = Math.abs(d.value) >= 1000 ? `${(d.value / 1000).toFixed(1)}ms` : `${d.value}us`;
    return `${sign}${v} (${sign}${d.pct.toFixed(0)}%)`;
  }
  if (unit === 'ms') return `${sign}${d.value}ms (${sign}${d.pct.toFixed(0)}%)`;
  return `${sign}${d.value} (${sign}${d.pct.toFixed(0)}%)`;
}

interface TraceComparisonProps {
  logA: ChatLog;
  logB: ChatLog;
}

export function TraceComparison({ logA, logB }: TraceComparisonProps) {
  const { t } = useTranslation();
  const lifecycleA = logA.lifecycle_timing as LifecycleTiming | undefined;
  const lifecycleB = logB.lifecycle_timing as LifecycleTiming | undefined;
  const handlersA = (logA.handler_timings as HandlerTiming[] | undefined) || [];
  const handlersB = (logB.handler_timings as HandlerTiming[] | undefined) || [];

  // Build handler lookup by name
  const handlerMapA = new Map(handlersA.map((h) => [h.handler, h]));
  const handlerMapB = new Map(handlersB.map((h) => [h.handler, h]));
  const allHandlers = [...new Set([...handlerMapA.keys(), ...handlerMapB.keys()])];

  return (
    <div className="space-y-5">
      {/* Top-level comparison */}
      <div>
        <p className="text-xs font-medium uppercase text-slate-500 mb-2">{t('trace.comparison.overview')}</p>
        <div className="overflow-x-auto">
          <table className="w-full text-xs">
            <thead>
              <tr className="border-b border-slate-100">
                <th className="py-1.5 pr-3 text-left text-slate-400 font-medium">{t('trace.comparison.metric')}</th>
                <th className="py-1.5 px-3 text-right text-indigo-600 font-medium">{t('trace.comparison.sideA')}</th>
                <th className="py-1.5 px-3 text-right text-amber-600 font-medium">{t('trace.comparison.sideB')}</th>
                <th className="py-1.5 pl-3 text-right text-slate-400 font-medium">{t('trace.comparison.delta')}</th>
              </tr>
            </thead>
            <tbody className="font-mono">
              <ComparisonRow label={t('trace.comparison.latency')} a={logA.latency_ms} b={logB.latency_ms} unit="ms" />
              <ComparisonRow label={t('trace.comparison.ttfb')} a={logA.ttft_ms} b={logB.ttft_ms} unit="ms" />
              <ComparisonRow label={t('trace.comparison.tokensIn')} a={logA.tokens_in} b={logB.tokens_in} unit="" lowerIsBetter={false} />
              <ComparisonRow label={t('trace.comparison.tokensOut')} a={logA.tokens_out} b={logB.tokens_out} unit="" lowerIsBetter={false} />
              <ComparisonRow label={t('trace.comparison.cost')} a={logA.cost_usd} b={logB.cost_usd} unit="usd" />
            </tbody>
          </table>
        </div>
      </div>

      {/* Lifecycle comparison */}
      {(lifecycleA || lifecycleB) && (
        <div>
          <p className="text-xs font-medium uppercase text-slate-500 mb-2">{t('trace.comparison.lifecycle')}</p>
          <table className="w-full text-xs">
            <thead>
              <tr className="border-b border-slate-100">
                <th className="py-1.5 pr-3 text-left text-slate-400 font-medium">{t('trace.comparison.phase')}</th>
                <th className="py-1.5 px-3 text-right text-indigo-600 font-medium">{t('trace.comparison.sideA')}</th>
                <th className="py-1.5 px-3 text-right text-amber-600 font-medium">{t('trace.comparison.sideB')}</th>
                <th className="py-1.5 pl-3 text-right text-slate-400 font-medium">{t('trace.comparison.delta')}</th>
              </tr>
            </thead>
            <tbody className="font-mono">
              <ComparisonRow label={t('trace.comparison.pipeline')} a={lifecycleA?.pipeline_ms} b={lifecycleB?.pipeline_ms} unit="ms" />
              <ComparisonRow label={t('trace.comparison.provider')} a={lifecycleA?.provider_request_ms} b={lifecycleB?.provider_request_ms} unit="ms" />
              <ComparisonRow label={t('trace.comparison.postResponse')} a={lifecycleA?.post_response_ms} b={lifecycleB?.post_response_ms} unit="ms" />
              <ComparisonRow label={t('common.total')} a={lifecycleA?.total_ms} b={lifecycleB?.total_ms} unit="ms" />
            </tbody>
          </table>
        </div>
      )}

      {/* Handler-level comparison */}
      {allHandlers.length > 0 && (
        <div>
          <p className="text-xs font-medium uppercase text-slate-500 mb-2">{t('trace.comparison.handlerTiming')}</p>
          <table className="w-full text-xs">
            <thead>
              <tr className="border-b border-slate-100">
                <th className="py-1.5 pr-3 text-left text-slate-400 font-medium">{t('trace.comparison.handler')}</th>
                <th className="py-1.5 px-3 text-right text-indigo-600 font-medium">{t('trace.comparison.sideA')}</th>
                <th className="py-1.5 px-3 text-right text-amber-600 font-medium">{t('trace.comparison.sideB')}</th>
                <th className="py-1.5 pl-3 text-right text-slate-400 font-medium">{t('trace.comparison.delta')}</th>
              </tr>
            </thead>
            <tbody className="font-mono">
              {allHandlers.map((name) => {
                const hA = handlerMapA.get(name);
                const hB = handlerMapB.get(name);
                return (
                  <ComparisonRow
                    key={name}
                    label={name}
                    a={hA?.duration_us}
                    b={hB?.duration_us}
                    unit="us"
                  />
                );
              })}
            </tbody>
          </table>
        </div>
      )}

      {/* Status / Model comparison */}
      <div>
        <p className="text-xs font-medium uppercase text-slate-500 mb-2">{t('trace.comparison.context')}</p>
        <div className="grid grid-cols-2 gap-4 text-xs">
          <div className="space-y-1">
            <p className="font-medium text-indigo-600">{t('trace.comparison.sideA')}</p>
            <p><span className="text-slate-400">{t('trace.comparison.model')}:</span> {logA.model || '-'}</p>
            <p><span className="text-slate-400">{t('trace.comparison.providerLabel')}:</span> {logA.provider || '-'}</p>
            <p><span className="text-slate-400">{t('common.status')}:</span> <span className={logA.status === 'success' ? 'text-emerald-600' : 'text-rose-600'}>{logA.status}</span></p>
            <p><span className="text-slate-400">{t('trace.comparison.streaming')}:</span> {logA.is_streaming ? t('trace.comparison.yes') : t('trace.comparison.no')}</p>
          </div>
          <div className="space-y-1">
            <p className="font-medium text-amber-600">{t('trace.comparison.sideB')}</p>
            <p><span className="text-slate-400">{t('trace.comparison.model')}:</span> {logB.model || '-'}</p>
            <p><span className="text-slate-400">{t('trace.comparison.providerLabel')}:</span> {logB.provider || '-'}</p>
            <p><span className="text-slate-400">{t('common.status')}:</span> <span className={logB.status === 'success' ? 'text-emerald-600' : 'text-rose-600'}>{logB.status}</span></p>
            <p><span className="text-slate-400">{t('trace.comparison.streaming')}:</span> {logB.is_streaming ? t('trace.comparison.yes') : t('trace.comparison.no')}</p>
          </div>
        </div>
      </div>
    </div>
  );
}

const ComparisonRow = memo(function ComparisonRow({
  label,
  a,
  b,
  unit,
  lowerIsBetter = true,
}: {
  label: string;
  a: number | undefined | null;
  b: number | undefined | null;
  unit: string;
  lowerIsBetter?: boolean;
}) {
  const d = delta(a, b);
  return (
    <tr className="border-b border-slate-50">
      <td className="py-1.5 pr-3 text-slate-600 font-sans">{label}</td>
      <td className="py-1.5 px-3 text-right text-slate-700">{fmt(a, unit)}</td>
      <td className="py-1.5 px-3 text-right text-slate-700">{fmt(b, unit)}</td>
      <td className={`py-1.5 pl-3 text-right text-[10px] ${deltaColor(d, lowerIsBetter)}`}>
        {deltaLabel(d, unit)}
      </td>
    </tr>
  );
});
