import type { ChatLog } from '@/api/console';
import { useTranslation } from 'react-i18next';

interface LifecycleTiming {
  pipeline_ms?: number;
  provider_request_ms?: number;
  post_response_ms?: number;
  total_ms?: number;
}

interface RetryAttempt {
  attempt: number;
  duration_ms: number;
  status: string;
  error?: string;
}

function fmt(ms: number | undefined): string {
  if (ms === undefined || ms === null) return '-';
  if (ms < 1) return '<1ms';
  return `${ms}ms`;
}

const segments = [
  { key: 'pipeline_ms', labelKey: 'trace.phasePipeline', color: 'bg-indigo-500', barColor: '#6366f1' },
  { key: 'provider_request_ms', labelKey: 'trace.phaseProvider', color: 'bg-amber-500', barColor: '#f59e0b' },
  { key: 'post_response_ms', labelKey: 'trace.phasePost', color: 'bg-teal-500', barColor: '#14b8a6' },
] as const;

interface RequestWaterfallProps {
  log: ChatLog;
}

export function RequestWaterfall({ log }: RequestWaterfallProps) {
  const { t } = useTranslation();
  const lifecycle = log.lifecycle_timing as LifecycleTiming | undefined;
  const retries = log.retry_attempts as RetryAttempt[] | undefined;

  if (!lifecycle && (!retries || retries.length === 0)) return null;

  const total = lifecycle?.total_ms || 0;

  return (
    <div className="space-y-3">
      {/* Lifecycle waterfall */}
      {lifecycle && total > 0 && (
        <div>
          <p className="text-xs font-medium uppercase text-slate-500">{t('trace.requestLifecycle')}</p>
          {/* Stacked bar */}
          <div className="mt-2 flex h-6 rounded overflow-hidden bg-slate-100">
            {segments.map(({ key, barColor }) => {
              const ms = lifecycle[key] ?? 0;
              if (ms === 0) return null;
              const pct = (ms / total) * 100;
              return (
                <div
                  key={key}
                  className="h-full transition-all"
                  style={{ width: `${Math.max(1, pct)}%`, backgroundColor: barColor }}
                  title={`${key}: ${ms}ms`}
                />
              );
            })}
          </div>
          {/* Legend */}
          <div className="mt-1.5 flex items-center gap-4">
            {segments.map(({ key, labelKey, color }) => {
              const ms = lifecycle[key];
              if (ms === undefined || ms === 0) return null;
              return (
                <div key={key} className="flex items-center gap-1">
                  <div className={`w-2.5 h-2.5 rounded-sm ${color}`} />
                  <span className="text-[11px] text-slate-600">{t(labelKey)}</span>
                  <span className="text-[10px] font-mono text-slate-400">{fmt(ms)}</span>
                </div>
              );
            })}
            <span className="ml-auto text-[10px] font-mono text-slate-400">
              {t('trace.totalLabel')}{fmt(total)}
            </span>
          </div>
        </div>
      )}

      {/* Trace context */}
      {(log.trace_id || log.session_id) && (
        <div className="flex flex-wrap gap-3 text-[11px] text-slate-500">
          {log.trace_id && (
            <span>
              <span className="text-slate-400">{t('trace.traceLabel')}</span>{' '}
              <span className="font-mono">{log.trace_id}</span>
            </span>
          )}
          {log.span_id && (
            <span>
              <span className="text-slate-400">{t('trace.spanLabel')}</span>{' '}
              <span className="font-mono">{log.span_id}</span>
            </span>
          )}
          {log.session_id && (
            <span>
              <span className="text-slate-400">{t('trace.sessionLabel')}</span>{' '}
              <span className="font-mono">{log.session_id}</span>
            </span>
          )}
        </div>
      )}

      {/* Retry attempts */}
      {retries && retries.length > 0 && (
        <div>
          <p className="text-xs font-medium uppercase text-slate-500">
            {t('trace.retryAttempts')} ({retries.length})
          </p>
          <div className="mt-1.5 space-y-1">
            {retries.map((r) => (
              <div key={r.attempt} className="flex items-center gap-2 text-[11px]">
                <span className="w-8 text-slate-400 font-mono">#{r.attempt}</span>
                <div className="flex-1 h-3 rounded bg-slate-100 overflow-hidden">
                  <div
                    className={`h-full rounded ${r.status === 'ok' ? 'bg-emerald-500' : 'bg-rose-400'}`}
                    style={{
                      width: `${Math.max(3, (r.duration_ms / Math.max(...retries.map((a) => a.duration_ms), 1)) * 100)}%`,
                    }}
                  />
                </div>
                <span className="w-14 text-right font-mono text-slate-500">{fmt(r.duration_ms)}</span>
                <span
                  className={`rounded px-1 py-0.5 text-[9px] font-medium ${
                    r.status === 'ok'
                      ? 'bg-emerald-50 text-emerald-700'
                      : 'bg-rose-50 text-rose-700'
                  }`}
                >
                  {r.status}
                </span>
                {r.error && (
                  <span className="text-[10px] text-rose-400 truncate max-w-[200px]" title={r.error}>
                    {r.error}
                  </span>
                )}
              </div>
            ))}
          </div>
        </div>
      )}
    </div>
  );
}
