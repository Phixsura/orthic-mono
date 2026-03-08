import { useState, useEffect } from 'react';
import { useTranslation } from 'react-i18next';
import { useQuery, useMutation, useQueryClient } from '@tanstack/react-query';
import toast from 'react-hot-toast';
import {
  Play,
  Square,
  TestTube2,
  RefreshCw,
  Gauge,
  Clock,
  CheckCircle2,
  XCircle,
  Zap,
  Activity,
} from 'lucide-react';
import { cn } from '@/lib/utils';
import { Card } from '@/components/ui';
import {
  syntheticApi,
  ScenarioTemplate,
  ScenarioConfig,
  TestSyntheticResponse,
} from '@/api/synthetic';
import { routesApi, Route } from '@/api/console';

export function SyntheticTrafficPage() {
  const { t } = useTranslation();
  const queryClient = useQueryClient();
  const [selectedScenarios, setSelectedScenarios] = useState<ScenarioConfig[]>([]);
  const [rpm, setRpm] = useState(60);
  const [selectedRouteId, setSelectedRouteId] = useState<string | undefined>();
  const [testResult, setTestResult] = useState<TestSyntheticResponse | null>(null);
  const [testScenarioId, setTestScenarioId] = useState<string>('');

  // Queries
  const { data: status, isLoading: statusLoading } = useQuery({
    queryKey: ['synthetic', 'status'],
    queryFn: syntheticApi.getStatus,
    refetchInterval: 5000, // Poll every 5s when running
  });

  const { data: scenarios = [] } = useQuery({
    queryKey: ['synthetic', 'scenarios'],
    queryFn: () => syntheticApi.listScenarios(),
  });

  const { data: routesData } = useQuery({
    queryKey: ['routes'],
    queryFn: () => routesApi.list({ per_page: 100 }),
  });
  const routes = routesData?.data || [];

  // Initialize selected scenarios from system defaults
  useEffect(() => {
    if (scenarios.length > 0 && selectedScenarios.length === 0) {
      const defaults = scenarios.slice(0, 3).map((s, idx) => ({
        scenario_id: s.id,
        weight: idx === 0 ? 0.5 : idx === 1 ? 0.3 : 0.2,
      }));
      setSelectedScenarios(defaults);
      setTestScenarioId(scenarios[0]?.id || '');
    }
  }, [scenarios, selectedScenarios.length]);

  // Mutations
  const startMutation = useMutation({
    mutationFn: syntheticApi.start,
    onSuccess: () => {
      toast.success(t('playground.syntheticStarted'));
      queryClient.invalidateQueries({ queryKey: ['synthetic'] });
    },
    onError: (error: Error) => {
      toast.error(error.message || t('playground.failedToStart'));
    },
  });

  const stopMutation = useMutation({
    mutationFn: syntheticApi.stop,
    onSuccess: () => {
      toast.success(t('playground.syntheticStopped'));
      queryClient.invalidateQueries({ queryKey: ['synthetic'] });
    },
    onError: (error: Error) => {
      toast.error(error.message || t('playground.failedToStop'));
    },
  });

  const testMutation = useMutation({
    mutationFn: syntheticApi.test,
    onSuccess: (result) => {
      setTestResult(result);
      if (result.success) {
        toast.success(t('playground.testCompleted', { latency: result.latency_ms }));
      } else {
        toast.error(result.error || t('playground.testFailed'));
      }
    },
    onError: (error: Error) => {
      toast.error(error.message || t('playground.testRequestFailed'));
    },
  });

  const handleStart = () => {
    if (selectedScenarios.length === 0) {
      toast.error(t('playground.selectScenarioError'));
      return;
    }
    startMutation.mutate({
      requests_per_minute: rpm,
      scenarios: selectedScenarios,
      route_id: selectedRouteId,
    });
  };

  const handleTest = () => {
    if (!testScenarioId) {
      toast.error(t('playground.selectTestScenarioError'));
      return;
    }
    testMutation.mutate({ scenario_id: testScenarioId });
  };

  const toggleScenario = (scenario: ScenarioTemplate) => {
    setSelectedScenarios((prev) => {
      const exists = prev.find((s) => s.scenario_id === scenario.id);
      if (exists) {
        return prev.filter((s) => s.scenario_id !== scenario.id);
      }
      return [...prev, { scenario_id: scenario.id, weight: 0.1 }];
    });
  };

  const updateWeight = (scenarioId: string, weight: number) => {
    setSelectedScenarios((prev) =>
      prev.map((s) =>
        s.scenario_id === scenarioId ? { ...s, weight: Math.max(0, Math.min(1, weight)) } : s
      )
    );
  };

  const isRunning = status?.is_running || false;
  const config = status?.config;

  if (statusLoading) {
    return (
      <div className="flex h-64 items-center justify-center">
        <RefreshCw className="h-8 w-8 animate-spin text-indigo-500" />
      </div>
    );
  }

  return (
    <div className="space-y-6">
      {/* Header */}
      <div className="flex items-center justify-between">
        <div>
          <h2 className="text-xl font-semibold text-slate-900">{t('playground.syntheticTraffic')}</h2>
          <p className="text-slate-500 mt-1">
            {t('playground.syntheticTrafficDesc')}
          </p>
        </div>
        <div className="flex items-center gap-3">
          {isRunning ? (
            <button
              onClick={() => stopMutation.mutate()}
              disabled={stopMutation.isPending}
              className={cn(
                'flex items-center gap-2 px-4 py-2 rounded-lg font-medium transition-all',
                'bg-red-50 text-red-600 border border-red-200 hover:bg-red-100',
                'disabled:opacity-50 disabled:cursor-not-allowed'
              )}
            >
              <Square className="h-4 w-4" />
              {stopMutation.isPending ? t('playground.stopping') : t('playground.stop')}
            </button>
          ) : (
            <button
              onClick={handleStart}
              disabled={startMutation.isPending || selectedScenarios.length === 0}
              className={cn(
                'flex items-center gap-2 px-4 py-2 rounded-lg font-medium transition-all',
                'bg-indigo-600 text-white shadow-sm hover:bg-indigo-700',
                'disabled:opacity-50 disabled:cursor-not-allowed'
              )}
            >
              <Play className="h-4 w-4" />
              {startMutation.isPending ? t('playground.starting') : t('playground.startTraffic')}
            </button>
          )}
        </div>
      </div>

      {/* Status Panel */}
      {isRunning && config && (
        <Card>
          <div className="flex items-center gap-3 mb-4">
            <div className="w-3 h-3 rounded-full bg-emerald-500 animate-pulse" />
            <h2 className="text-lg font-semibold text-slate-900">{t('playground.trafficRunning')}</h2>
          </div>
          <div className="grid grid-cols-2 md:grid-cols-4 gap-4">
            <div className="bg-slate-50 rounded-xl p-4 border border-slate-100">
              <div className="flex items-center gap-2 text-slate-500 text-sm mb-1">
                <Gauge className="h-4 w-4" />
                {t('playground.rpm')}
              </div>
              <div className="text-2xl font-bold text-slate-900">{config.requests_per_minute}</div>
            </div>
            <div className="bg-slate-50 rounded-xl p-4 border border-slate-100">
              <div className="flex items-center gap-2 text-slate-500 text-sm mb-1">
                <Activity className="h-4 w-4" />
                {t('playground.requestsSent')}
              </div>
              <div className="text-2xl font-bold text-slate-900">{config.requests_sent}</div>
            </div>
            <div className="bg-slate-50 rounded-xl p-4 border border-slate-100">
              <div className="flex items-center gap-2 text-slate-500 text-sm mb-1">
                <CheckCircle2 className="h-4 w-4 text-emerald-500" />
                {t('common.success')}
              </div>
              <div className="text-2xl font-bold text-emerald-600">
                {config.stats?.success_count || 0}
              </div>
            </div>
            <div className="bg-slate-50 rounded-xl p-4 border border-slate-100">
              <div className="flex items-center gap-2 text-slate-500 text-sm mb-1">
                <XCircle className="h-4 w-4 text-red-500" />
                {t('playground.errors')}
              </div>
              <div className="text-2xl font-bold text-red-600">
                {config.stats?.error_count || 0}
              </div>
            </div>
          </div>
          {config.stats && (
            <div className="mt-4 pt-4 border-t border-slate-200 grid grid-cols-2 gap-4">
              <div className="text-slate-500 text-sm">
                {t('playground.avgLatency')}:{' '}
                <span className="text-slate-900 font-medium">
                  {config.stats.avg_latency_ms.toFixed(1)}ms
                </span>
              </div>
              <div className="text-slate-500 text-sm">
                {t('playground.totalTokens')}:{' '}
                <span className="text-slate-900 font-medium">
                  {config.stats.total_tokens.toLocaleString()}
                </span>
              </div>
            </div>
          )}
        </Card>
      )}

      <div className="grid grid-cols-1 lg:grid-cols-3 gap-6">
        {/* Configuration Panel */}
        <div className="lg:col-span-2 space-y-6">
          {/* RPM & Route Selection */}
          <Card>
            <h2 className="text-lg font-semibold text-slate-900 mb-4">{t('playground.configuration')}</h2>
            <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
              <div>
                <label className="block text-sm font-medium text-slate-700 mb-2">
                  {t('playground.requestsPerMinute')}
                </label>
                <input
                  type="number"
                  min={1}
                  max={1000}
                  value={rpm}
                  onChange={(e) => setRpm(Number(e.target.value))}
                  disabled={isRunning}
                  className={cn(
                    'w-full px-4 py-2 rounded-lg border border-slate-200 bg-white',
                    'text-slate-900 placeholder-slate-400',
                    'focus:outline-none focus:ring-2 focus:ring-indigo-500/20 focus:border-indigo-500',
                    'disabled:opacity-50 disabled:cursor-not-allowed disabled:bg-slate-50'
                  )}
                />
              </div>
              <div>
                <label className="block text-sm font-medium text-slate-700 mb-2">{t('playground.routeOptional')}</label>
                <select
                  value={selectedRouteId || ''}
                  onChange={(e) => setSelectedRouteId(e.target.value || undefined)}
                  disabled={isRunning}
                  className={cn(
                    'w-full px-4 py-2 rounded-lg border border-slate-200 bg-white',
                    'text-slate-900',
                    'focus:outline-none focus:ring-2 focus:ring-indigo-500/20 focus:border-indigo-500',
                    'disabled:opacity-50 disabled:cursor-not-allowed disabled:bg-slate-50'
                  )}
                >
                  <option value="">{t('playground.allRoutes')}</option>
                  {routes.map((route: Route) => (
                    <option key={route.id} value={route.id}>
                      {route.name}
                    </option>
                  ))}
                </select>
              </div>
            </div>
          </Card>

          {/* Scenarios */}
          <Card>
            <h2 className="text-lg font-semibold text-slate-900 mb-4">{t('playground.scenarios')}</h2>
            <div className="space-y-3">
              {scenarios.map((scenario) => {
                const selected = selectedScenarios.find((s) => s.scenario_id === scenario.id);
                return (
                  <button
                    type="button"
                    key={scenario.id}
                    className={cn(
                      'flex items-center gap-4 p-4 rounded-xl border-2 transition-all cursor-pointer text-left w-full',
                      selected
                        ? 'border-indigo-500 bg-indigo-50'
                        : 'border-slate-200 bg-white hover:border-slate-300'
                    )}
                    onClick={() => !isRunning && toggleScenario(scenario)}
                  >
                    <div
                      className={cn(
                        'w-5 h-5 rounded-md border-2 flex items-center justify-center transition-colors',
                        selected
                          ? 'bg-indigo-500 border-indigo-500'
                          : 'border-slate-300'
                      )}
                    >
                      {selected && <CheckCircle2 className="h-3 w-3 text-white" />}
                    </div>
                    <div className="flex-1">
                      <div className="flex items-center gap-2">
                        <span className="text-slate-900 font-medium">{scenario.name}</span>
                        <span
                          className={cn(
                            'text-xs px-2 py-0.5 rounded-full',
                            scenario.scenario_type === 'success'
                              ? 'bg-emerald-100 text-emerald-700'
                              : scenario.scenario_type === 'error'
                              ? 'bg-red-100 text-red-700'
                              : scenario.scenario_type === 'slow'
                              ? 'bg-amber-100 text-amber-700'
                              : 'bg-blue-100 text-blue-700'
                          )}
                        >
                          {scenario.scenario_type}
                        </span>
                      </div>
                      {scenario.description && (
                        <p className="text-sm text-slate-500 mt-1">{scenario.description}</p>
                      )}
                    </div>
                    {selected && (
                      <div className="flex items-center gap-2" onClick={(e) => e.stopPropagation()}>
                        <label className="text-xs text-slate-500">{t('playground.weight')}:</label>
                        <input
                          type="number"
                          min={0}
                          max={1}
                          step={0.1}
                          value={selected.weight}
                          onChange={(e) => updateWeight(scenario.id, Number(e.target.value))}
                          disabled={isRunning}
                          className={cn(
                            'w-16 px-2 py-1 rounded-lg border border-slate-200 bg-white',
                            'text-slate-900 text-sm text-center',
                            'focus:outline-none focus:ring-1 focus:ring-indigo-500',
                            'disabled:opacity-50'
                          )}
                        />
                      </div>
                    )}
                  </button>
                );
              })}
            </div>
            {selectedScenarios.length > 0 && (
              <div className="mt-4 pt-4 border-t border-slate-200">
                <div className="text-sm text-slate-500">
                  {t('playground.totalWeight')}:{' '}
                  <span
                    className={cn(
                      'font-medium',
                      Math.abs(selectedScenarios.reduce((sum, s) => sum + s.weight, 0) - 1) < 0.01
                        ? 'text-emerald-600'
                        : 'text-amber-600'
                    )}
                  >
                    {selectedScenarios.reduce((sum, s) => sum + s.weight, 0).toFixed(2)}
                  </span>
                  <span className="text-slate-400 ml-2">{t('playground.shouldBeOne')}</span>
                </div>
              </div>
            )}
          </Card>
        </div>

        {/* Test Panel */}
        <div className="space-y-6">
          <Card>
            <h2 className="text-lg font-semibold text-slate-900 mb-4 flex items-center gap-2">
              <TestTube2 className="h-5 w-5 text-indigo-500" />
              {t('playground.singleTest')}
            </h2>
            <div className="space-y-4">
              <div>
                <label className="block text-sm font-medium text-slate-700 mb-2">{t('playground.scenario')}</label>
                <select
                  value={testScenarioId}
                  onChange={(e) => setTestScenarioId(e.target.value)}
                  className={cn(
                    'w-full px-4 py-2 rounded-lg border border-slate-200 bg-white',
                    'text-slate-900',
                    'focus:outline-none focus:ring-2 focus:ring-indigo-500/20 focus:border-indigo-500'
                  )}
                >
                  {scenarios.map((scenario) => (
                    <option key={scenario.id} value={scenario.id}>
                      {scenario.name}
                    </option>
                  ))}
                </select>
              </div>
              <button
                onClick={handleTest}
                disabled={testMutation.isPending || !testScenarioId}
                className={cn(
                  'w-full flex items-center justify-center gap-2 px-4 py-2 rounded-lg',
                  'font-medium transition-all',
                  'bg-slate-100 text-slate-700 hover:bg-slate-200 border border-slate-200',
                  'disabled:opacity-50 disabled:cursor-not-allowed'
                )}
              >
                <Zap className="h-4 w-4" />
                {testMutation.isPending ? t('playground.testing') : t('playground.runTest')}
              </button>
            </div>

            {/* Test Result */}
            {testResult && (
              <div className="mt-6 pt-6 border-t border-slate-200">
                <h3 className="text-sm font-medium text-slate-700 mb-3">{t('playground.result')}</h3>
                <div
                  className={cn(
                    'p-4 rounded-xl border',
                    testResult.success
                      ? 'bg-emerald-50 border-emerald-200'
                      : 'bg-red-50 border-red-200'
                  )}
                >
                  <div className="flex items-center gap-2 mb-2">
                    {testResult.success ? (
                      <CheckCircle2 className="h-5 w-5 text-emerald-600" />
                    ) : (
                      <XCircle className="h-5 w-5 text-red-600" />
                    )}
                    <span
                      className={cn(
                        'font-medium',
                        testResult.success ? 'text-emerald-700' : 'text-red-700'
                      )}
                    >
                      {testResult.success ? t('common.success') : t('common.error')}
                    </span>
                  </div>
                  <div className="space-y-2 text-sm">
                    <div className="flex items-center gap-2 text-slate-600">
                      <Clock className="h-4 w-4" />
                      {t('playground.latency')}: <span className="text-slate-900 font-medium">{testResult.latency_ms}ms</span>
                    </div>
                    {testResult.tokens && (
                      <div className="text-slate-600">
                        {t('playground.tokensLabel')}: <span className="text-slate-900 font-medium">{testResult.tokens.input}</span> {t('playground.tokensIn')},{' '}
                        <span className="text-slate-900 font-medium">{testResult.tokens.output}</span> {t('playground.tokensOut')}
                      </div>
                    )}
                    {testResult.error && (
                      <div className="text-red-600 text-xs mt-2">{testResult.error}</div>
                    )}
                  </div>
                  <div className="mt-3 pt-3 border-t border-slate-200">
                    <div className="text-xs text-slate-500">{t('playground.metricsRecorded')}:</div>
                    <div className="flex flex-wrap gap-1 mt-1">
                      {testResult.metrics_recorded.map((metric) => (
                        <span
                          key={metric}
                          className="text-xs px-2 py-0.5 rounded-full bg-indigo-100 text-indigo-700"
                        >
                          {metric}
                        </span>
                      ))}
                    </div>
                  </div>
                </div>
              </div>
            )}
          </Card>
        </div>
      </div>
    </div>
  );
}
