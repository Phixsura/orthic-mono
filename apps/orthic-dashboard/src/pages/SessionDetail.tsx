import { useParams, Link } from 'react-router-dom';
import { useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { sessionsApi } from '@/api/console';
import { Card } from '@/components/ui';
import { Hash, Coins, Clock, Zap, CheckCircle, XCircle } from 'lucide-react';
import { SessionTimeline } from '@/components/trace/SessionTimeline';

function costFmt(usd: number): string {
  if (usd < 0.01) return `$${usd.toFixed(6)}`;
  return `$${usd.toFixed(4)}`;
}

export function SessionDetailPage() {
  const { id } = useParams<{ id: string }>();
  const { t } = useTranslation();

  const { data: detail, isLoading, error } = useQuery({
    queryKey: ['session-detail', id],
    queryFn: () => sessionsApi.get(id!),
    enabled: !!id,
  });

  if (isLoading) {
    return (
      <div className="space-y-6 p-6">
        <div className="h-8 w-48 bg-slate-200 rounded animate-pulse" />
        <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-4">
          {Array.from({ length: 6 }).map((_, i) => (
            <div key={i} className="h-24 bg-slate-200 rounded-xl animate-pulse" />
          ))}
        </div>
        <div className="h-96 bg-slate-200 rounded-xl animate-pulse" />
      </div>
    );
  }

  if (error || !detail) {
    return (
      <div className="space-y-4">
        <Link to="/sessions" className="text-sm text-indigo-600 hover:text-indigo-700">
          &larr; {t('sessions.backToSessions')}
        </Link>
        <div className="rounded-lg border border-rose-200 bg-rose-50 px-4 py-8 text-center text-rose-700">
          {t('sessions.notFoundOrFailed')}
        </div>
      </div>
    );
  }

  const successRate = detail.request_count > 0
    ? ((detail.success_count / detail.request_count) * 100).toFixed(1)
    : '0';

  return (
    <div className="space-y-6">
      {/* Breadcrumb */}
      <div className="flex items-center gap-2 text-sm">
        <Link to="/sessions" className="text-indigo-600 hover:text-indigo-700">{t('sessions.title')}</Link>
        <span className="text-slate-400">/</span>
        <span className="font-mono text-slate-700 truncate max-w-xs" title={detail.session_id}>
          {detail.session_id.length > 24
            ? `${detail.session_id.slice(0, 12)}...${detail.session_id.slice(-8)}`
            : detail.session_id}
        </span>
      </div>

      {/* Summary stats */}
      <div className="grid grid-cols-2 md:grid-cols-3 lg:grid-cols-6 gap-4">
        <Card>
          <div className="text-center">
            <Hash className="mx-auto h-5 w-5 text-slate-400 mb-1" />
            <p className="text-[10px] font-medium uppercase text-slate-400">{t('sessions.statRequests')}</p>
            <p className="text-xl font-semibold text-slate-900">{detail.request_count}</p>
          </div>
        </Card>
        <Card>
          <div className="text-center">
            <Zap className="mx-auto h-5 w-5 text-slate-400 mb-1" />
            <p className="text-[10px] font-medium uppercase text-slate-400">{t('sessions.statTokens')}</p>
            <p className="text-xl font-semibold text-slate-900">
              {(detail.total_tokens_in + detail.total_tokens_out).toLocaleString()}
            </p>
          </div>
        </Card>
        <Card>
          <div className="text-center">
            <Coins className="mx-auto h-5 w-5 text-slate-400 mb-1" />
            <p className="text-[10px] font-medium uppercase text-slate-400">{t('sessions.statCost')}</p>
            <p className="text-xl font-semibold text-slate-900">{costFmt(detail.total_cost_usd)}</p>
          </div>
        </Card>
        <Card>
          <div className="text-center">
            <CheckCircle className="mx-auto h-5 w-5 text-emerald-500 mb-1" />
            <p className="text-[10px] font-medium uppercase text-slate-400">{t('sessions.statSuccess')}</p>
            <p className="text-xl font-semibold text-emerald-600">{detail.success_count}</p>
          </div>
        </Card>
        <Card>
          <div className="text-center">
            <XCircle className="mx-auto h-5 w-5 text-rose-500 mb-1" />
            <p className="text-[10px] font-medium uppercase text-slate-400">{t('sessions.statErrors')}</p>
            <p className="text-xl font-semibold text-rose-600">{detail.error_count}</p>
          </div>
        </Card>
        <Card>
          <div className="text-center">
            <Clock className="mx-auto h-5 w-5 text-slate-400 mb-1" />
            <p className="text-[10px] font-medium uppercase text-slate-400">{t('sessions.statSuccessRate')}</p>
            <p className="text-xl font-semibold text-slate-900">{successRate}%</p>
          </div>
        </Card>
      </div>

      {/* Timeline */}
      <Card>
        <h3 className="text-sm font-semibold text-slate-900 mb-4">{t('sessions.requestTimeline')}</h3>
        <SessionTimeline requests={detail.requests} />
      </Card>

      {/* Link to logs */}
      <div className="text-sm text-slate-500">
        <Link
          to={`/logs?session_id=${detail.session_id}`}
          className="text-indigo-600 hover:text-indigo-700"
        >
          {t('sessions.viewAllLogs')} &rarr;
        </Link>
      </div>
    </div>
  );
}
