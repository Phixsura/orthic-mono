import type { ChatLog } from '@/api/console';
import { RequestWaterfall } from './RequestWaterfall';
import { PipelineWaterfall } from './PipelineWaterfall';
import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { ChevronDown, ChevronRight, CheckCircle, XCircle, Wrench } from 'lucide-react';
import { formatDateTime } from '@/lib/utils';

interface SessionTimelineProps {
  requests: ChatLog[];
}

interface TreeNode {
  request: ChatLog;
  children: TreeNode[];
  depth: number;
}

/** Build a call-chain tree from a flat list using response_id / previous_response_id links. */
function buildCallTree(requests: ChatLog[]): TreeNode[] {
  const byResponseId = new Map<string, ChatLog>();
  for (const req of requests) {
    if (req.response_id) {
      byResponseId.set(req.response_id, req);
    }
  }

  const roots: ChatLog[] = [];
  const childMap = new Map<string, ChatLog[]>();

  for (const req of requests) {
    if (!req.previous_response_id || !byResponseId.has(req.previous_response_id)) {
      roots.push(req);
    } else {
      const parentId = req.previous_response_id;
      if (!childMap.has(parentId)) childMap.set(parentId, []);
      childMap.get(parentId)!.push(req);
    }
  }

  function buildNode(req: ChatLog, depth: number): TreeNode {
    const children = (req.response_id ? childMap.get(req.response_id) : undefined) ?? [];
    return {
      request: req,
      depth,
      children: children.map((c) => buildNode(c, depth + 1)),
    };
  }

  return roots.map((r) => buildNode(r, 0));
}

/** Flatten a tree into a pre-order list for rendering. */
function flattenTree(nodes: TreeNode[]): TreeNode[] {
  const result: TreeNode[] = [];
  for (const node of nodes) {
    result.push(node);
    result.push(...flattenTree(node.children));
  }
  return result;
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
  const { t } = useTranslation();
  const [expandedIdx, setExpandedIdx] = useState<number | null>(null);

  if (!requests || requests.length === 0) return null;

  const tree = buildCallTree(requests);
  const flat = flattenTree(tree);

  return (
    <div className="space-y-2">
      {flat.map((node, idx) => {
        const log = node.request;
        const expanded = expandedIdx === idx;
        const isSuccess = log.status === 'success';
        const toolCount = log.tools_used?.length ?? 0;

        return (
          <div key={log.logid} className="relative">
            {/* Timeline line */}
            {idx < flat.length - 1 && (
              <div
                className="absolute top-8 bottom-0 w-px bg-slate-200"
                style={{ left: `${node.depth * 24 + 15}px` }}
              />
            )}

            {/* Request row */}
            <div style={{ paddingLeft: `${node.depth * 24}px` }}>
              <button
                onClick={() => setExpandedIdx(expanded ? null : idx)}
                className="flex w-full items-start gap-3 rounded-lg p-2 text-left transition-colors hover:bg-slate-50"
              >
                {/* Tree connector for child nodes */}
                {node.depth > 0 && (
                  <span className="flex-shrink-0 text-slate-300 text-xs font-mono leading-[18px]">
                    &mdash;
                  </span>
                )}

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
                    {toolCount > 0 && (
                      <span className="inline-flex items-center gap-1 rounded-full bg-violet-100 px-2 py-0.5 text-[10px] font-medium text-violet-700">
                        <Wrench className="h-2.5 w-2.5" />
                        {t('trace.session.toolsUsedBadge', { num: toolCount })}
                      </span>
                    )}
                    <span className="text-[10px] text-slate-400">{formatDateTime(log.created_at)}</span>
                  </div>
                  <div className="mt-0.5 flex items-center gap-3 text-[11px] text-slate-500">
                    <span>{fmt(log.latency_ms)} {t('trace.session.latency')}</span>
                    {log.tokens_total != null && <span>{log.tokens_total} {t('trace.session.tokens')}</span>}
                    {log.cost_usd != null && <span>{costFmt(log.cost_usd)}</span>}
                    {log.error_message && (
                      <span className="text-rose-500 truncate max-w-[200px]" title={log.error_message}>
                        {log.error_message}
                      </span>
                    )}
                  </div>
                </div>
              </button>
            </div>

            {/* Expanded detail */}
            {expanded && (
              <div
                className="mt-1 space-y-3 rounded-lg border border-slate-100 bg-slate-50/50 p-3"
                style={{ marginLeft: `${node.depth * 24 + 36}px` }}
              >
                <PipelineWaterfall log={log} />
                <RequestWaterfall log={log} />
                {toolCount > 0 && (
                  <div>
                    <p className="text-[10px] font-medium uppercase text-slate-400 mb-1">{t('trace.session.toolsUsed')}</p>
                    <div className="flex flex-wrap gap-1.5">
                      {log.tools_used!.map((tool, tIdx) => (
                        <span
                          key={tIdx}
                          className="rounded bg-violet-50 border border-violet-200 px-1.5 py-0.5 text-[10px] font-mono text-violet-700"
                        >
                          {tool.name}
                        </span>
                      ))}
                    </div>
                  </div>
                )}
                {log.prompt_content && (
                  <div>
                    <p className="text-[10px] font-medium uppercase text-slate-400 mb-1">{t('trace.session.prompt')}</p>
                    <pre className="max-h-32 overflow-auto rounded bg-white p-2 text-[11px] text-slate-600 border border-slate-100">
                      {log.prompt_content}
                    </pre>
                  </div>
                )}
                {log.response_content && (
                  <div>
                    <p className="text-[10px] font-medium uppercase text-slate-400 mb-1">{t('trace.session.response')}</p>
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
