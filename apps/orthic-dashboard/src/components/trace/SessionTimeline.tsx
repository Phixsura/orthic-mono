import type { ChatLog } from '@/api/console';
import { RequestWaterfall } from './RequestWaterfall';
import { PipelineWaterfall } from './PipelineWaterfall';
import { useState } from 'react';
import { ChevronDown, ChevronRight, CheckCircle, XCircle } from 'lucide-react';
import { formatDateTime } from '@/lib/utils';

interface SessionTimelineProps {
  requests: ChatLog[];
}

function fmt(ms: number | undefined | null): string {
  if (ms === undefined || ms === null) return '-';
  if (ms < 1) return '<1ms';
  return `${ms}ms`;
}

function costFmt(usd: number | undefined | null): string {
  if (usd === undefined || usd === null) return '-';
  if (usd < 0.01) return `$${usd.toFixed(6)}`;
  return `$${usd.toFixed(4)}`;
}

export function SessionTimeline({ requests }: SessionTimelineProps) {
  const [expandedIdx, setExpandedIdx] = useState<number | null>(null);

  if (!requests || requests.length === 0) return null;

  return (
    <div className="space-y-2">
      {requests.map((log, idx) => {
        const expanded = expandedIdx === idx;
        const isSuccess = log.status === 'success';

        return (
          <div key={log.logid} className="relative">
            {/* Timeline line */}
            {idx < requests.length - 1 && (
              <div className="absolute left-[15px] top-8 bottom-0 w-px bg-slate-200" />
            )}

            {/* Request row */}
            <button
              onClick={() => setExpandedIdx(expanded ? null : idx)}
              className="flex w-full items-start gap-3 rounded-lg p-2 text-left transition-colors hover:bg-slate-50"
            >
              {/* Timeline dot */}
              <div className="mt-0.5 flex-shrink-0">
                {isSuccess ? (
                  <CheckCircle className="h-[18px] w-[18px] text-emerald-500" />
                ) : (
                  <XCircle className="h-[18px] w-[18px] text-rose-500" />
                )}
              </div>

              {/* Request summary */}
              <div className="flex-1 min-w-0">
                <div className="flex items-center gap-2">
                  {expanded ? (
                    <ChevronDown className="h-3.5 w-3.5 text-slate-400 flex-shrink-0" />
                  ) : (
                    <ChevronRight className="h-3.5 w-3.5 text-slate-400 flex-shrink-0" />
                  )}
                  <span className="text-xs font-mono text-slate-500">#{idx + 1}</span>
                  {log.model && (
                    <span className="rounded bg-slate-100 px-1.5 py-0.5 text-[10px] font-medium text-slate-600">
                      {log.model}
                    </span>
                  )}
                  <span className="text-[10px] text-slate-400">{formatDateTime(log.created_at)}</span>
                </div>
                <div className="mt-0.5 flex items-center gap-3 text-[11px] text-slate-500">
                  <span>{fmt(log.latency_ms)} latency</span>
                  {log.tokens_total != null && <span>{log.tokens_total} tokens</span>}
                  {log.cost_usd != null && <span>{costFmt(log.cost_usd)}</span>}
                  {log.error_message && (
                    <span className="text-rose-500 truncate max-w-[200px]" title={log.error_message}>
                      {log.error_message}
                    </span>
                  )}
                </div>
              </div>
            </button>

            {/* Expanded detail */}
            {expanded && (
              <div className="ml-9 mt-1 space-y-3 rounded-lg border border-slate-100 bg-slate-50/50 p-3">
                <PipelineWaterfall log={log} />
                <RequestWaterfall log={log} />
                {log.prompt_content && (
                  <div>
                    <p className="text-[10px] font-medium uppercase text-slate-400 mb-1">Prompt</p>
                    <pre className="max-h-32 overflow-auto rounded bg-white p-2 text-[11px] text-slate-600 border border-slate-100">
                      {log.prompt_content}
                    </pre>
                  </div>
                )}
                {log.response_content && (
                  <div>
                    <p className="text-[10px] font-medium uppercase text-slate-400 mb-1">Response</p>
                    <pre className="max-h-32 overflow-auto rounded bg-white p-2 text-[11px] text-slate-600 border border-slate-100">
                      {log.response_content}
                    </pre>
                  </div>
                )}
              </div>
            )}
          </div>
        );
      })}
    </div>
  );
}
