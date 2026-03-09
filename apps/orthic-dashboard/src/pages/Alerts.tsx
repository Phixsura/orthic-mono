import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { useQuery, useMutation, useQueryClient } from '@tanstack/react-query';
import { consoleApi } from '@/api/client';
import { Card, Button, StatusBadge, Modal, ModalFooter, Input, ConfirmDialog } from '@/components/ui';
import {
  Bell,
  Plus,
  Trash2,
  Edit3,
  RefreshCw,
  DollarSign,
  TrendingUp,
  Clock,
  Check,
  X,
} from 'lucide-react';
import { formatDateTime, formatRelativeTime } from '@/lib/utils';
import toast from 'react-hot-toast';

// ==================== Types ====================

interface AlertRule {
  id: string;
  name: string;
  metric: string;
  condition: 'gt' | 'lt' | 'gte' | 'lte';
  threshold: number;
  period: string;
  webhook_url: string | null;
  channels: string[];
  enabled: boolean;
  last_triggered_at: string | null;
  created_at: string;
  updated_at: string;
}

interface AlertHistory {
  id: string;
  rule_id: string;
  rule_name: string;
  metric: string;
  value: number;
  threshold: number;
  status: string;
  triggered_at: string;
  resolved_at: string | null;
}

interface BudgetStatus {
  daily_limit: number | null;
  daily_used: number;
  monthly_limit: number | null;
  monthly_used: number;
}

interface AlertRuleListResponse {
  items: AlertRule[];
  total: number;
  page: number;
  per_page: number;
  total_pages: number;
}

interface AlertHistoryListResponse {
  items: AlertHistory[];
  total: number;
  page: number;
  per_page: number;
  total_pages: number;
}

// Metric options for alert configuration
const ALERT_METRICS = [
  { value: 'cost.daily', labelKey: 'alerts.metricDailyCost' },
  { value: 'cost.monthly', labelKey: 'alerts.metricMonthlyCost' },
  { value: 'requests.rate', labelKey: 'alerts.metricRequestRate' },
  { value: 'errors.rate', labelKey: 'alerts.metricErrorRate' },
  { value: 'latency.p95', labelKey: 'alerts.metricP95Latency' },
  { value: 'tokens.daily', labelKey: 'alerts.metricDailyTokens' },
];

const CONDITION_LABELS: Record<string, string> = {
  gt: '>',
  lt: '<',
  gte: '>=',
  lte: '<=',
};

// ==================== Component ====================

export function AlertsPage() {
  const { t } = useTranslation();
  const queryClient = useQueryClient();
  const [activeTab, setActiveTab] = useState<'configuration' | 'history'>('configuration');
  const [modalOpen, setModalOpen] = useState(false);
  const [editingRule, setEditingRule] = useState<AlertRule | null>(null);
  const [deleteConfirmId, setDeleteConfirmId] = useState<string | null>(null);

  // Form state
  const [formName, setFormName] = useState('');
  const [formMetric, setFormMetric] = useState('cost.daily');
  const [formCondition, setFormCondition] = useState<'gt' | 'lt' | 'gte' | 'lte'>('gt');
  const [formThreshold, setFormThreshold] = useState('');
  const [formWebhookUrl, setFormWebhookUrl] = useState('');

  // Fetch budget status
  const { data: budgetData } = useQuery({
    queryKey: ['budget-status'],
    queryFn: async () => {
      try {
        const response = await consoleApi.get<BudgetStatus>('/billing/budget');
        return response.data;
      } catch (err) {
        console.warn('Failed to fetch budget status, using defaults', err);
        return {
          daily_limit: 100_000_000,
          daily_used: 0,
          monthly_limit: 2_000_000_000,
          monthly_used: 0,
        } as BudgetStatus;
      }
    },
  });

  // Fetch alert rules
  const { data: rulesData, isLoading: rulesLoading, error: rulesError, refetch: refetchRules } = useQuery({
    queryKey: ['alert-rules'],
    queryFn: async () => {
      const response = await consoleApi.get<AlertRuleListResponse>('/alerts/rules');
      return response.data.items;
    },
  });

  // Fetch alert history
  const { data: historyData, isLoading: historyLoading, error: historyError } = useQuery({
    queryKey: ['alert-history'],
    queryFn: async () => {
      const response = await consoleApi.get<AlertHistoryListResponse>('/alerts/history');
      return response.data.items;
    },
    enabled: activeTab === 'history',
  });

  // Create/Update mutation
  const saveMutation = useMutation({
    mutationFn: async (data: {
      id?: string;
      name: string;
      metric: string;
      condition: string;
      threshold: number;
      webhook_url?: string;
    }) => {
      if (data.id) {
        return consoleApi.patch(`/alerts/rules/${data.id}`, data);
      }
      return consoleApi.post('/alerts/rules', data);
    },
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['alert-rules'] });
      closeModal();
      toast.success(editingRule ? t('alerts.ruleUpdated') : t('alerts.ruleCreated'));
    },
    onError: () => {
      toast.error(t('alerts.saveFailed'));
    },
  });

  // Delete mutation
  const deleteMutation = useMutation({
    mutationFn: (id: string) => consoleApi.delete(`/alerts/rules/${id}`),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['alert-rules'] });
      toast.success(t('alerts.ruleDeleted'));
    },
    onError: () => {
      toast.error(t('alerts.deleteFailed'));
    },
  });

  // Toggle mutation
  const toggleMutation = useMutation({
    mutationFn: ({ id, enabled }: { id: string; enabled: boolean }) =>
      consoleApi.patch(`/alerts/rules/${id}`, { enabled }),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['alert-rules'] });
    },
    onError: () => {
      toast.error(t('alerts.toggleFailed'));
    },
  });

  const openCreateModal = () => {
    setEditingRule(null);
    setFormName('');
    setFormMetric('cost.daily');
    setFormCondition('gt');
    setFormThreshold('');
    setFormWebhookUrl('');
    setModalOpen(true);
  };

  const openEditModal = (rule: AlertRule) => {
    setEditingRule(rule);
    setFormName(rule.name);
    setFormMetric(rule.metric);
    setFormCondition(rule.condition);
    setFormThreshold(String(rule.threshold));
    setFormWebhookUrl(rule.webhook_url || '');
    setModalOpen(true);
  };

  const closeModal = () => {
    setModalOpen(false);
    setEditingRule(null);
  };

  const handleFormSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    handleSubmit();
  };

  const handleSubmit = () => {
    const threshold = parseFloat(formThreshold);
    if (!formName.trim() || !formThreshold || isNaN(threshold)) {
      toast.error(t('alerts.validationError'));
      return;
    }
    saveMutation.mutate({
      id: editingRule?.id,
      name: formName,
      metric: formMetric,
      condition: formCondition,
      threshold,
      webhook_url: formWebhookUrl || undefined,
    });
  };

  // Budget progress helper
  const getBudgetPercent = (used: number, limit: number | null) => {
    if (!limit || limit === 0) return 0;
    return Math.min((used / limit) * 100, 100);
  };

  const formatMicrocents = (mc: number) => `$${(mc / 100_000_000).toFixed(2)}`;

  const tabs = [
    { id: 'configuration' as const, label: t('alerts.configuration') },
    { id: 'history' as const, label: t('alerts.history') },
  ];

  return (
    <div className="space-y-6">
      {/* Budget Status Cards */}
      <div className="grid grid-cols-1 gap-4 md:grid-cols-2">
        {/* Daily Budget */}
        <Card>
          <div className="flex items-center justify-between">
            <div className="flex items-center gap-3">
              <div className="rounded-lg bg-amber-100 p-2">
                <DollarSign className="h-5 w-5 text-amber-600" />
              </div>
              <div>
                <p className="text-sm font-medium text-slate-500">{t('alerts.dailyBudget')}</p>
                <p className="text-lg font-semibold text-slate-900">
                  {formatMicrocents(budgetData?.daily_used || 0)}
                  {budgetData?.daily_limit && (
                    <span className="text-sm font-normal text-slate-400">
                      {' '}
                      / {formatMicrocents(budgetData.daily_limit)}
                    </span>
                  )}
                </p>
              </div>
            </div>
            <TrendingUp className="h-5 w-5 text-slate-300" />
          </div>
          {budgetData?.daily_limit && (
            <div className="mt-3">
              <div className="h-2 w-full rounded-full bg-slate-100">
                <div
                  className={`h-2 rounded-full transition-all ${
                    getBudgetPercent(budgetData.daily_used, budgetData.daily_limit) > 80
                      ? 'bg-rose-500'
                      : getBudgetPercent(budgetData.daily_used, budgetData.daily_limit) > 50
                        ? 'bg-amber-500'
                        : 'bg-emerald-500'
                  }`}
                  style={{
                    width: `${getBudgetPercent(budgetData.daily_used, budgetData.daily_limit)}%`,
                  }}
                />
              </div>
              <p className="mt-1 text-xs text-slate-400">
                {getBudgetPercent(budgetData.daily_used, budgetData.daily_limit).toFixed(1)}%{' '}
                {t('alerts.used')}
              </p>
            </div>
          )}
        </Card>

        {/* Monthly Budget */}
        <Card>
          <div className="flex items-center justify-between">
            <div className="flex items-center gap-3">
              <div className="rounded-lg bg-indigo-100 p-2">
                <DollarSign className="h-5 w-5 text-indigo-600" />
              </div>
              <div>
                <p className="text-sm font-medium text-slate-500">{t('alerts.monthlyBudget')}</p>
                <p className="text-lg font-semibold text-slate-900">
                  {formatMicrocents(budgetData?.monthly_used || 0)}
                  {budgetData?.monthly_limit && (
                    <span className="text-sm font-normal text-slate-400">
                      {' '}
                      / {formatMicrocents(budgetData.monthly_limit)}
                    </span>
                  )}
                </p>
              </div>
            </div>
            <TrendingUp className="h-5 w-5 text-slate-300" />
          </div>
          {budgetData?.monthly_limit && (
            <div className="mt-3">
              <div className="h-2 w-full rounded-full bg-slate-100">
                <div
                  className={`h-2 rounded-full transition-all ${
                    getBudgetPercent(budgetData.monthly_used, budgetData.monthly_limit) > 80
                      ? 'bg-rose-500'
                      : getBudgetPercent(budgetData.monthly_used, budgetData.monthly_limit) > 50
                        ? 'bg-amber-500'
                        : 'bg-emerald-500'
                  }`}
                  style={{
                    width: `${getBudgetPercent(budgetData.monthly_used, budgetData.monthly_limit)}%`,
                  }}
                />
              </div>
              <p className="mt-1 text-xs text-slate-400">
                {getBudgetPercent(budgetData.monthly_used, budgetData.monthly_limit).toFixed(1)}%{' '}
                {t('alerts.used')}
              </p>
            </div>
          )}
        </Card>
      </div>

      {/* Tabs */}
      <div className="flex items-center justify-between border-b border-slate-200">
        <div className="flex">
          {tabs.map((tab) => (
            <button
              key={tab.id}
              onClick={() => setActiveTab(tab.id)}
              className={`px-4 py-3 text-sm font-medium border-b-2 transition-colors ${
                activeTab === tab.id
                  ? 'border-indigo-500 text-indigo-600'
                  : 'border-transparent text-slate-500 hover:text-slate-700 hover:border-slate-300'
              }`}
            >
              {tab.label}
            </button>
          ))}
        </div>
        {activeTab === 'configuration' && (
          <div className="flex items-center gap-2 pb-2">
            <Button
              variant="secondary"
              onClick={() => refetchRules()}
              icon={<RefreshCw className="h-4 w-4" />}
              size="sm"
            >
              {t('common.refresh')}
            </Button>
            <Button onClick={openCreateModal} icon={<Plus className="h-4 w-4" />} size="sm">
              {t('alerts.createRule')}
            </Button>
          </div>
        )}
      </div>

      {(rulesError || historyError) && (
        <div className="rounded-lg border border-rose-200 bg-rose-50 px-4 py-3 text-sm text-rose-700">
          {t('alerts.loadFailed')}
        </div>
      )}

      {/* Configuration Tab */}
      {activeTab === 'configuration' && (
        <div className="space-y-4">
          {rulesLoading ? (
            Array.from({ length: 3 }).map((_, i) => (
              <Card key={i}>
                <div className="flex items-center gap-4">
                  <div className="h-10 w-10 animate-pulse rounded-lg bg-slate-100" />
                  <div className="flex-1 space-y-2">
                    <div className="h-4 w-48 animate-pulse rounded bg-slate-100" />
                    <div className="h-3 w-64 animate-pulse rounded bg-slate-100" />
                  </div>
                </div>
              </Card>
            ))
          ) : rulesData && rulesData.length > 0 ? (
            rulesData.map((rule) => (
              <Card key={rule.id}>
                <div className="flex items-center justify-between">
                  <div className="flex items-center gap-4">
                    <div
                      className={`rounded-lg p-2 ${
                        rule.enabled ? 'bg-emerald-100' : 'bg-slate-100'
                      }`}
                    >
                      <Bell
                        className={`h-5 w-5 ${
                          rule.enabled ? 'text-emerald-600' : 'text-slate-400'
                        }`}
                      />
                    </div>
                    <div>
                      <div className="flex items-center gap-2">
                        <h3 className="text-sm font-medium text-slate-900">{rule.name}</h3>
                        <StatusBadge status={rule.enabled ? 'active' : 'inactive'}>
                          {rule.enabled ? t('common.active') : t('common.inactive')}
                        </StatusBadge>
                      </div>
                      <p className="mt-0.5 text-sm text-slate-500">
                        {(() => { const m = ALERT_METRICS.find((m) => m.value === rule.metric); return m ? t(m.labelKey) : rule.metric; })()}{' '}
                        {CONDITION_LABELS[rule.condition]} {rule.threshold}
                        {rule.webhook_url && (
                          <span className="ml-2 text-indigo-500">{t('alerts.webhookConfigured')}</span>
                        )}
                      </p>
                      {rule.last_triggered_at && (
                        <p className="mt-0.5 text-xs text-slate-400">
                          {t('alerts.lastTriggered')}: {formatRelativeTime(rule.last_triggered_at)}
                        </p>
                      )}
                    </div>
                  </div>
                  <div className="flex items-center gap-1">
                    <button
                      onClick={() =>
                        toggleMutation.mutate({ id: rule.id, enabled: !rule.enabled })
                      }
                      className={`rounded-lg p-2 transition-colors ${
                        rule.enabled
                          ? 'text-emerald-500 hover:bg-emerald-50'
                          : 'text-slate-400 hover:bg-slate-100'
                      }`}
                      title={rule.enabled ? t('common.disable') : t('common.enable')}
                    >
                      {rule.enabled ? (
                        <Check className="h-4 w-4" />
                      ) : (
                        <X className="h-4 w-4" />
                      )}
                    </button>
                    <button
                      onClick={() => openEditModal(rule)}
                      className="rounded-lg p-2 text-slate-400 hover:bg-slate-100 hover:text-slate-600 transition-colors"
                      title={t('common.edit')}
                    >
                      <Edit3 className="h-4 w-4" />
                    </button>
                    <button
                      onClick={() => setDeleteConfirmId(rule.id)}
                      className="rounded-lg p-2 text-slate-400 hover:bg-rose-50 hover:text-rose-600 transition-colors"
                      title={t('common.delete')}
                    >
                      <Trash2 className="h-4 w-4" />
                    </button>
                  </div>
                </div>
              </Card>
            ))
          ) : (
            <Card>
              <div className="py-8 text-center">
                <Bell className="mx-auto h-12 w-12 text-slate-300" />
                <p className="mt-4 text-lg font-medium text-slate-900">{t('alerts.noRules')}</p>
                <p className="mt-1 text-sm text-slate-500">{t('alerts.noRulesDesc')}</p>
                <Button onClick={openCreateModal} className="mt-4" icon={<Plus className="h-4 w-4" />}>
                  {t('alerts.createRule')}
                </Button>
              </div>
            </Card>
          )}
        </div>
      )}

      {/* History Tab */}
      {activeTab === 'history' && (
        <Card padding="none">
          <div className="overflow-x-auto">
            <table className="w-full">
              <thead>
                <tr className="border-b border-slate-200 bg-slate-50">
                  <th className="px-4 py-3 text-left text-xs font-medium uppercase text-slate-500">
                    {t('alerts.triggeredAt')}
                  </th>
                  <th className="px-4 py-3 text-left text-xs font-medium uppercase text-slate-500">
                    {t('alerts.ruleName')}
                  </th>
                  <th className="px-4 py-3 text-left text-xs font-medium uppercase text-slate-500">
                    {t('alerts.metric')}
                  </th>
                  <th className="px-4 py-3 text-left text-xs font-medium uppercase text-slate-500">
                    {t('alerts.value')}
                  </th>
                  <th className="px-4 py-3 text-left text-xs font-medium uppercase text-slate-500">
                    {t('alerts.threshold')}
                  </th>
                  <th className="px-4 py-3 text-left text-xs font-medium uppercase text-slate-500">
                    {t('common.status')}
                  </th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-100">
                {historyLoading ? (
                  Array.from({ length: 5 }).map((_, i) => (
                    <tr key={i}>
                      <td className="px-4 py-3">
                        <div className="h-4 w-28 animate-pulse rounded bg-slate-100" />
                      </td>
                      <td className="px-4 py-3">
                        <div className="h-4 w-32 animate-pulse rounded bg-slate-100" />
                      </td>
                      <td className="px-4 py-3">
                        <div className="h-4 w-20 animate-pulse rounded bg-slate-100" />
                      </td>
                      <td className="px-4 py-3">
                        <div className="h-4 w-16 animate-pulse rounded bg-slate-100" />
                      </td>
                      <td className="px-4 py-3">
                        <div className="h-4 w-16 animate-pulse rounded bg-slate-100" />
                      </td>
                      <td className="px-4 py-3">
                        <div className="h-5 w-16 animate-pulse rounded-full bg-slate-100" />
                      </td>
                    </tr>
                  ))
                ) : historyData && historyData.length > 0 ? (
                  historyData.map((entry) => (
                    <tr key={entry.id} className="hover:bg-slate-50 transition-colors">
                      <td className="px-4 py-3 text-sm text-slate-500">
                        <span title={formatDateTime(entry.triggered_at)}>
                          {formatRelativeTime(entry.triggered_at)}
                        </span>
                      </td>
                      <td className="px-4 py-3 text-sm font-medium text-slate-900">
                        {entry.rule_name}
                      </td>
                      <td className="px-4 py-3 text-sm text-slate-500">{entry.metric}</td>
                      <td className="px-4 py-3 text-sm font-mono text-slate-700">{entry.value}</td>
                      <td className="px-4 py-3 text-sm font-mono text-slate-500">
                        {entry.threshold}
                      </td>
                      <td className="px-4 py-3">
                        <StatusBadge
                          status={
                            entry.status === 'triggered'
                              ? 'error'
                              : entry.status === 'resolved'
                                ? 'active'
                                : 'pending'
                          }
                        >
                          {t(`alerts.status_${entry.status}`, entry.status)}
                        </StatusBadge>
                      </td>
                    </tr>
                  ))
                ) : (
                  <tr>
                    <td colSpan={6} className="px-6 py-12 text-center">
                      <div className="text-slate-500">
                        <Clock className="mx-auto h-12 w-12 text-slate-300" />
                        <p className="mt-4 text-lg font-medium text-slate-900">
                          {t('alerts.noHistory')}
                        </p>
                        <p className="mt-1 text-sm text-slate-500">
                          {t('alerts.noHistoryDesc')}
                        </p>
                      </div>
                    </td>
                  </tr>
                )}
              </tbody>
            </table>
          </div>
        </Card>
      )}

      {/* Delete Confirmation Dialog */}
      <ConfirmDialog
        isOpen={!!deleteConfirmId}
        onClose={() => setDeleteConfirmId(null)}
        onConfirm={() => {
          if (deleteConfirmId) {
            deleteMutation.mutate(deleteConfirmId, {
              onSuccess: () => setDeleteConfirmId(null),
            });
          }
        }}
        title={t('alerts.deleteRuleTitle', 'Delete Alert Rule')}
        description={t('alerts.deleteRuleConfirm', 'Are you sure you want to delete this alert rule? This action cannot be undone.')}
        confirmText={t('common.delete', 'Delete')}
        cancelText={t('common.cancel', 'Cancel')}
        variant="danger"
        loading={deleteMutation.isPending}
      />

      {/* Create/Edit Alert Rule Modal */}
      <Modal
        isOpen={modalOpen}
        onClose={closeModal}
        title={editingRule ? t('alerts.editRule') : t('alerts.createRule')}
        size="md"
      >
        <form onSubmit={handleFormSubmit} className="space-y-4">
          <Input
            label={t('alerts.ruleName')}
            placeholder={t('alerts.ruleNamePlaceholder')}
            value={formName}
            onChange={(e) => setFormName(e.target.value)}
            required
          />

          <div>
            <label className="mb-1 block text-sm font-medium text-slate-700">
              {t('alerts.metric')}
            </label>
            <select
              value={formMetric}
              onChange={(e) => setFormMetric(e.target.value)}
              className="h-10 w-full rounded-lg border border-slate-200 bg-white px-3 text-sm text-slate-900 focus:border-indigo-500 focus:outline-none focus:ring-2 focus:ring-indigo-500/20"
            >
              {ALERT_METRICS.map((m) => (
                <option key={m.value} value={m.value}>
                  {t(m.labelKey)}
                </option>
              ))}
            </select>
          </div>

          <div className="grid grid-cols-2 gap-4">
            <div>
              <label className="mb-1 block text-sm font-medium text-slate-700">
                {t('alerts.condition')}
              </label>
              <select
                value={formCondition}
                onChange={(e) => setFormCondition(e.target.value as 'gt' | 'lt' | 'gte' | 'lte')}
                className="h-10 w-full rounded-lg border border-slate-200 bg-white px-3 text-sm text-slate-900 focus:border-indigo-500 focus:outline-none focus:ring-2 focus:ring-indigo-500/20"
              >
                <option value="gt">&gt; {t('alerts.greaterThan')}</option>
                <option value="gte">&gt;= {t('alerts.greaterOrEqual')}</option>
                <option value="lt">&lt; {t('alerts.lessThan')}</option>
                <option value="lte">&lt;= {t('alerts.lessOrEqual')}</option>
              </select>
            </div>
            <Input
              label={t('alerts.threshold')}
              type="number"
              placeholder="100"
              value={formThreshold}
              onChange={(e) => setFormThreshold(e.target.value)}
              required
            />
          </div>

          <Input
            label={`${t('alerts.webhookUrl')} (${t('common.optional')})`}
            placeholder="https://hooks.slack.com/..."
            value={formWebhookUrl}
            onChange={(e) => setFormWebhookUrl(e.target.value)}
          />

          <ModalFooter>
            <Button type="button" variant="secondary" onClick={closeModal}>
              {t('common.cancel')}
            </Button>
            <Button type="submit" loading={saveMutation.isPending}>
              {editingRule ? t('common.save') : t('common.create')}
            </Button>
          </ModalFooter>
        </form>
      </Modal>
    </div>
  );
}

export default AlertsPage;
