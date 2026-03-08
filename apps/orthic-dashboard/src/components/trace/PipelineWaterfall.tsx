import type { ChatLog } from '@/api/console';
import { useTranslation } from 'react-i18next';

interface HandlerTiming {
  phase: string;
  step: string;
  handler: string;
  duration_us: number;
  status: string;
  parallel: boolean;
}

interface PhaseGroup {
  phase: string;
  handlers: HandlerTiming[];
  total_us: number;
}

function groupByPhase(timings: HandlerTiming[]): PhaseGroup[] {
  const map = new Map<string, HandlerTiming[]>();
  for (const t of timings) {
    const list = map.get(t.phase) || [];
    list.push(t);
    map.set(t.phase, list);
  }
  const groups: PhaseGroup[] = [];
  for (const [phase, handlers] of map) {
    // For parallel handlers, total time is max duration; for sequential, sum
    const hasParallel = handlers.some((h) => h.parallel);
    const total_us = hasParallel
      ? Math.max(...handlers.map((h) => h.duration_us))
      : handlers.reduce((sum, h) => sum + h.duration_us, 0);
    groups.push({ phase, handlers, total_us });
  }
  return groups;
}

function formatDuration(us: number): string {
  if (us >= 1000) return `${(us / 1000).toFixed(1)}ms`;
  return `${us}µs`;
}

function statusColor(status: string): string {
  switch (status) {
    case 'ok':
      return 'bg-emerald-500';
    case 'skipped':
      return 'bg-slate-300';
    default:
      return 'bg-rose-500';
  }
}

function statusBg(status: string): string {
  switch (status) {
    case 'ok':
      return 'bg-emerald-50 text-emerald-700';
    case 'skipped':
      return 'bg-slate-50 text-slate-500';
    default:
      return 'bg-rose-50 text-rose-700';
  }
}

function phaseLabel(phase: string): string {
  return phase
    .replace(/^pre_request_/, '')
    .replace(/^pre_forward_/, '')
    .replace(/^post_response_/, '')
    .replace(/_/g, ' ');
}

function phaseTag(phase: string): string {
  if (phase.startsWith('pre_request')) return 'PRE';
  if (phase.startsWith('pre_forward')) return 'FWD';
  if (phase.startsWith('post_response')) return 'POST';
  return '';
}

function phaseTagColor(phase: string): string {
  if (phase.startsWith('pre_request')) return 'bg-indigo-100 text-indigo-700';
  if (phase.startsWith('pre_forward')) return 'bg-amber-100 text-amber-700';
  if (phase.startsWith('post_response')) return 'bg-teal-100 text-teal-700';
  return 'bg-slate-100 text-slate-600';
}

interface PipelineWaterfallProps {
  log: ChatLog;
}

export function PipelineWaterfall({ log }: PipelineWaterfallProps) {
  const { t } = useTranslation();
  const timings = log.handler_timings as HandlerTiming[] | undefined;
  if (!timings || timings.length === 0) return null;

  const phases = groupByPhase(timings);
  const maxDuration = Math.max(...timings.map((t) => t.duration_us), 1);

  return (
    <div>
      <p className="text-xs font-medium uppercase text-slate-500">{t('trace.handlerTiming')}</p>
      <div className="mt-2 space-y-3">
        {phases.map((group) => (
          <div key={group.phase}>
            {/* Phase header */}
            <div className="flex items-center gap-2 mb-1">
              <span
                className={`inline-block rounded px-1.5 py-0.5 text-[10px] font-semibold uppercase ${phaseTagColor(group.phase)}`}
              >
                {phaseTag(group.phase)}
              </span>
              <span className="text-xs font-medium text-slate-600 capitalize">
                {phaseLabel(group.phase)}
              </span>
              <span className="text-[10px] text-slate-400 ml-auto font-mono">
                {formatDuration(group.total_us)}
              </span>
            </div>
            {/* Handler bars */}
            <div className="space-y-1 pl-2 border-l-2 border-slate-100 ml-1">
              {group.handlers.map((h, i) => {
                const pct = (h.duration_us / maxDuration) * 100;
                return (
                  <div key={`${h.handler}-${i}`} className="flex items-center gap-2">
                    <span className="w-28 truncate text-[11px] text-slate-500 font-mono" title={h.handler}>
                      {h.handler}
                    </span>
                    <div className="flex-1 h-3 rounded bg-slate-100 overflow-hidden">
                      <div
                        className={`h-full rounded ${statusColor(h.status)} transition-all`}
                        style={{ width: `${Math.max(1.5, pct)}%` }}
                      />
                    </div>
                    <span className="w-16 text-right text-[10px] font-mono text-slate-500">
                      {formatDuration(h.duration_us)}
                    </span>
                    <span
                      className={`rounded px-1 py-0.5 text-[9px] font-medium ${statusBg(h.status)}`}
                    >
                      {h.status}
                    </span>
                  </div>
                );
              })}
            </div>
          </div>
        ))}
      </div>
      {/* Total */}
      <div className="mt-2 flex justify-end">
        <span className="text-[10px] text-slate-400 font-mono">
          {t('trace.totalLabel')}{formatDuration(timings.reduce((s, t) => s + t.duration_us, 0))}
        </span>
      </div>
    </div>
  );
}
