/**
 * Budget Management Page
 *
 * Unified view of workspace budgets, API key quotas, and route configs.
 * Color coding: green (<70%), yellow (70-90%), red (>90%).
 */

import { useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { Wallet, Key, Network, AlertTriangle } from 'lucide-react';
import { cn } from '@/lib/utils';
import { consoleApi } from '@/api/client';

// ==================== Types ====================

interface ApiKeyQuotaSummary {
  id: string;
  name: string;
  enabled: boolean;
  rpm_limit: number | null;
  tpm_limit: number | null;
  rpd_limit: number | null;
  tpd_limit: number | null;
  has_limits: boolean;
}

interface RouteBudgetSummary {
  id: string;
  name: string;
  enabled: boolean;
  daily_budget_usd: number | null;
  monthly_budget_usd: number | null;
  rpm_limit: number | null;
  tpm_limit: number | null;
  budget_action: string | null;
  has_budget: boolean;
}

interface BudgetOverview {
  daily_limit: number | null;
  daily_limit_formatted: string | null;
  daily_used: number;
  daily_used_formatted: string;
  daily_utilization_pct: number | null;
  monthly_limit: number | null;
  monthly_limit_formatted: string | null;
  monthly_used: number;
  monthly_used_formatted: string;
  monthly_utilization_pct: number | null;
  balance: number;
  balance_formatted: string;
  api_keys: ApiKeyQuotaSummary[];
  routes: RouteBudgetSummary[];
}

// ==================== API ====================

const budgetApi = {
  getOverview: async (): Promise<BudgetOverview> => {
    const res = await consoleApi.get<BudgetOverview>('/budget/overview');
    return res.data;
  },
};

// ==================== Helpers ====================

function utilizationColor(pct: number | null): string {
  if (pct === null) return 'text-gray-500';
  if (pct >= 90) return 'text-red-600';
  if (pct >= 70) return 'text-amber-600';
  return 'text-emerald-600';
}

function progressBarColor(pct: number | null): string {
  if (pct === null) return 'bg-gray-300';
  if (pct >= 90) return 'bg-red-500';
  if (pct >= 70) return 'bg-amber-500';
  return 'bg-emerald-500';
}

function formatNumber(n: number | null): string {
  if (n === null) return '-';
  return n.toLocaleString();
}

// ==================== Components ====================

function ProgressBar({ pct, label }: { pct: number | null; label: string }) {
  const clampedPct = pct !== null ? Math.min(pct, 100) : 0;

  return (
    <div className="space-y-1">
      <div className="flex justify-between text-sm">
        <span className="text-gray-600 dark:text-gray-400">{label}</span>
        <span className={cn('font-medium', utilizationColor(pct))}>
          {pct !== null ? `${pct.toFixed(1)}%` : 'No limit'}
        </span>
      </div>
      <div className="h-2 bg-gray-200 dark:bg-gray-700 rounded-full overflow-hidden">
        <div
          className={cn('h-full rounded-full transition-all', progressBarColor(pct))}
          style={{ width: `${clampedPct}%` }}
        />
      </div>
    </div>
  );
}

function BudgetCard({
  title,
  icon: Icon,
  used,
  limit,
  pct,
}: {
  title: string;
  icon: React.ElementType;
  used: string;
  limit: string | null;
  pct: number | null;
}) {
  return (
    <div className="bg-white dark:bg-gray-800 rounded-xl border border-gray-200 dark:border-gray-700 p-5">
      <div className="flex items-center gap-2 mb-3">
        <Icon className="w-5 h-5 text-gray-500 dark:text-gray-400" />
        <h3 className="text-sm font-medium text-gray-700 dark:text-gray-300">{title}</h3>
      </div>
      <div className="text-2xl font-bold text-gray-900 dark:text-gray-100 mb-1">{used}</div>
      <div className="text-sm text-gray-500 dark:text-gray-400 mb-3">
        {limit ? `of ${limit}` : 'No limit set'}
      </div>
      <ProgressBar pct={pct} label="" />
    </div>
  );
}

// ==================== Main ====================

export function BudgetPage() {
  const { t } = useTranslation();

  const { data, isLoading, error } = useQuery({
    queryKey: ['budget', 'overview'],
    queryFn: budgetApi.getOverview,
  });

  if (isLoading) {
    return (
      <div className="p-6 space-y-6 animate-pulse">
        <div className="h-8 w-48 bg-gray-200 dark:bg-gray-700 rounded" />
        <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
          {[1, 2, 3].map((i) => (
            <div key={i} className="h-40 bg-gray-200 dark:bg-gray-700 rounded-xl" />
          ))}
        </div>
      </div>
    );
  }

  if (error || !data) {
    return (
      <div className="p-6">
        <div className="bg-red-50 dark:bg-red-900/20 border border-red-200 dark:border-red-800 rounded-xl p-4 flex items-center gap-3">
          <AlertTriangle className="w-5 h-5 text-red-500" />
          <span className="text-red-700 dark:text-red-400">
            {t('budget.loadError', 'Failed to load budget data')}
          </span>
        </div>
      </div>
    );
  }

  const keysWithLimits = data.api_keys.filter((k) => k.has_limits);
  const routesWithBudget = data.routes.filter((r) => r.has_budget);

  return (
    <div className="space-y-6 overflow-auto h-full">
      {/* Header */}
      <div className="flex items-center gap-3">
        <div className="p-2 bg-emerald-50 rounded-xl">
          <Wallet className="h-6 w-6 text-emerald-600" />
        </div>
        <div>
          <h1 className="text-2xl font-bold text-slate-900">
            {t('budget.title', 'Budget & Quotas')}
          </h1>
          <p className="text-sm text-slate-500">
            {t('budget.description', 'Monitor spend, quotas, and credit balance')}
          </p>
        </div>
      </div>

      {/* Summary Cards */}
      <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
        <BudgetCard
          title={t('budget.dailySpend', 'Daily Spend')}
          icon={Wallet}
          used={data.daily_used_formatted}
          limit={data.daily_limit_formatted}
          pct={data.daily_utilization_pct}
        />
        <BudgetCard
          title={t('budget.monthlySpend', 'Monthly Spend')}
          icon={Wallet}
          used={data.monthly_used_formatted}
          limit={data.monthly_limit_formatted}
          pct={data.monthly_utilization_pct}
        />
        <div className="bg-white dark:bg-gray-800 rounded-xl border border-gray-200 dark:border-gray-700 p-5">
          <div className="flex items-center gap-2 mb-3">
            <Wallet className="w-5 h-5 text-gray-500 dark:text-gray-400" />
            <h3 className="text-sm font-medium text-gray-700 dark:text-gray-300">
              {t('budget.creditBalance', 'Credit Balance')}
            </h3>
          </div>
          <div className="text-2xl font-bold text-gray-900 dark:text-gray-100">
            {data.balance_formatted}
          </div>
        </div>
      </div>

      {/* API Key Quotas */}
      <div className="bg-white dark:bg-gray-800 rounded-xl border border-gray-200 dark:border-gray-700">
        <div className="px-5 py-4 border-b border-gray-200 dark:border-gray-700 flex items-center gap-2">
          <Key className="w-5 h-5 text-gray-500 dark:text-gray-400" />
          <h2 className="text-base font-semibold text-gray-900 dark:text-gray-100">
            {t('budget.apiKeyQuotas', 'API Key Quotas')}
          </h2>
          <span className="text-sm text-gray-500 dark:text-gray-400">
            ({keysWithLimits.length} {t('budget.withLimits', 'with limits')})
          </span>
        </div>
        <div className="overflow-x-auto">
          <table className="w-full text-sm">
            <thead>
              <tr className="border-b border-gray-100 dark:border-gray-700 text-gray-500 dark:text-gray-400">
                <th className="text-left px-5 py-3 font-medium">{t('budget.keyName', 'Name')}</th>
                <th className="text-left px-5 py-3 font-medium">{t('budget.status', 'Status')}</th>
                <th className="text-right px-5 py-3 font-medium">RPM</th>
                <th className="text-right px-5 py-3 font-medium">TPM</th>
                <th className="text-right px-5 py-3 font-medium">RPD</th>
                <th className="text-right px-5 py-3 font-medium">TPD</th>
              </tr>
            </thead>
            <tbody>
              {data.api_keys.map((key) => (
                <tr
                  key={key.id}
                  className="border-b border-gray-50 dark:border-gray-700/50 hover:bg-gray-50 dark:hover:bg-gray-700/30"
                >
                  <td className="px-5 py-3">
                    <div className="font-medium text-gray-900 dark:text-gray-100">
                      {key.name || key.id.slice(0, 12)}
                    </div>
                  </td>
                  <td className="px-5 py-3">
                    <span
                      className={cn(
                        'inline-flex items-center px-2 py-0.5 rounded-full text-xs font-medium',
                        key.enabled
                          ? 'bg-emerald-100 text-emerald-700 dark:bg-emerald-900/30 dark:text-emerald-400'
                          : 'bg-gray-100 text-gray-600 dark:bg-gray-700 dark:text-gray-400'
                      )}
                    >
                      {key.enabled ? t('common.enabled') : t('common.disabled')}
                    </span>
                  </td>
                  <td className="px-5 py-3 text-right text-gray-700 dark:text-gray-300 font-mono">
                    {formatNumber(key.rpm_limit)}
                  </td>
                  <td className="px-5 py-3 text-right text-gray-700 dark:text-gray-300 font-mono">
                    {formatNumber(key.tpm_limit)}
                  </td>
                  <td className="px-5 py-3 text-right text-gray-700 dark:text-gray-300 font-mono">
                    {formatNumber(key.rpd_limit)}
                  </td>
                  <td className="px-5 py-3 text-right text-gray-700 dark:text-gray-300 font-mono">
                    {formatNumber(key.tpd_limit)}
                  </td>
                </tr>
              ))}
              {data.api_keys.length === 0 && (
                <tr>
                  <td colSpan={6} className="px-5 py-8 text-center text-gray-500 dark:text-gray-400">
                    {t('budget.noApiKeys', 'No API keys configured')}
                  </td>
                </tr>
              )}
            </tbody>
          </table>
        </div>
      </div>

      {/* Routes */}
      <div className="bg-white dark:bg-gray-800 rounded-xl border border-gray-200 dark:border-gray-700">
        <div className="px-5 py-4 border-b border-gray-200 dark:border-gray-700 flex items-center gap-2">
          <Network className="w-5 h-5 text-gray-500 dark:text-gray-400" />
          <h2 className="text-base font-semibold text-gray-900 dark:text-gray-100">
            {t('budget.routes', 'Routes')}
          </h2>
          <span className="text-sm text-gray-500 dark:text-gray-400">
            ({routesWithBudget.length} {t('budget.withBudgets', 'with budgets')})
          </span>
        </div>
        <div className="overflow-x-auto">
          <table className="w-full text-sm">
            <thead>
              <tr className="border-b border-gray-100 dark:border-gray-700 text-gray-500 dark:text-gray-400">
                <th className="text-left px-5 py-3 font-medium">{t('budget.routeName', 'Route')}</th>
                <th className="text-left px-5 py-3 font-medium">{t('budget.status', 'Status')}</th>
                <th className="text-right px-5 py-3 font-medium">{t('budget.dailyBudget', 'Daily Budget')}</th>
                <th className="text-right px-5 py-3 font-medium">{t('budget.monthlyBudget', 'Monthly Budget')}</th>
                <th className="text-right px-5 py-3 font-medium">RPM</th>
                <th className="text-right px-5 py-3 font-medium">TPM</th>
                <th className="text-left px-5 py-3 font-medium">{t('budget.action', 'Action')}</th>
              </tr>
            </thead>
            <tbody>
              {data.routes.map((route) => (
                <tr
                  key={route.id}
                  className="border-b border-gray-50 dark:border-gray-700/50 hover:bg-gray-50 dark:hover:bg-gray-700/30"
                >
                  <td className="px-5 py-3">
                    <div className="font-medium text-gray-900 dark:text-gray-100">{route.name}</div>
                  </td>
                  <td className="px-5 py-3">
                    <span
                      className={cn(
                        'inline-flex items-center px-2 py-0.5 rounded-full text-xs font-medium',
                        route.enabled
                          ? 'bg-emerald-100 text-emerald-700 dark:bg-emerald-900/30 dark:text-emerald-400'
                          : 'bg-gray-100 text-gray-600 dark:bg-gray-700 dark:text-gray-400'
                      )}
                    >
                      {route.enabled ? t('common.enabled') : t('common.disabled')}
                    </span>
                  </td>
                  <td className="px-5 py-3 text-right text-gray-700 dark:text-gray-300 font-mono">
                    {route.daily_budget_usd !== null ? `$${route.daily_budget_usd.toFixed(2)}` : '-'}
                  </td>
                  <td className="px-5 py-3 text-right text-gray-700 dark:text-gray-300 font-mono">
                    {route.monthly_budget_usd !== null ? `$${route.monthly_budget_usd.toFixed(2)}` : '-'}
                  </td>
                  <td className="px-5 py-3 text-right text-gray-700 dark:text-gray-300 font-mono">
                    {formatNumber(route.rpm_limit)}
                  </td>
                  <td className="px-5 py-3 text-right text-gray-700 dark:text-gray-300 font-mono">
                    {formatNumber(route.tpm_limit)}
                  </td>
                  <td className="px-5 py-3 text-gray-700 dark:text-gray-300">
                    {route.budget_action || '-'}
                  </td>
                </tr>
              ))}
              {data.routes.length === 0 && (
                <tr>
                  <td colSpan={7} className="px-5 py-8 text-center text-gray-500 dark:text-gray-400">
                    {t('budget.noRoutes', 'No routes configured')}
                  </td>
                </tr>
              )}
            </tbody>
          </table>
        </div>
      </div>
    </div>
  );
}

export default BudgetPage;
