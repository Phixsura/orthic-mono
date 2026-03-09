import { useState, useMemo, useEffect, useCallback, useRef } from 'react';
import { useNavigate, useParams, useSearchParams } from 'react-router-dom';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import {
  routesApi,
  providersApi,
  CreateRouteConfigRequest,
  RoutingStrategy,
  ModelInfo,
  RouteConfig,
} from '@/api/console';
import { Card, Button, Input } from '@/components/ui';
import {
  ArrowLeft,
  AlertCircle,
  Loader2,
  Tag,
} from 'lucide-react';
import toast from 'react-hot-toast';
import { useTranslation } from 'react-i18next';
import {
  RouteConfigForm,
  generateConfigYaml,
  generateId,
  defaultTarget,
  defaultIntent,
  defaultQuota,
  defaultGuardrails,
  defaultPrompt,
  defaultTransform,
  defaultCache,
  defaultLogging,
  defaultRetry,
  RoutingTarget,
  SemanticIntent,
  QuotaConfig,
  GuardrailsConfig,
  PromptConfig,
  TransformConfig,
  CacheConfig,
  LoggingConfig,
  RetryConfig,
} from '@/components/routes/RouteConfigForm';

// ============================================================================
// Types
// ============================================================================

type VersionBump = 'patch' | 'minor' | 'major';

// ============================================================================
// Helpers
// ============================================================================

// Parse semver and increment based on bump type
const bumpVersion = (version: string, bump: VersionBump): string => {
  const match = version.match(/^v?(\d+)\.(\d+)\.(\d+)$/);
  if (match) {
    let [, major, minor, patch] = match.map(Number);
    switch (bump) {
      case 'major':
        major++;
        minor = 0;
        patch = 0;
        break;
      case 'minor':
        minor++;
        patch = 0;
        break;
      case 'patch':
      default:
        patch++;
        break;
    }
    return `v${major}.${minor}.${patch}`;
  }
  return 'v1.0.0';
};

// Get latest version from existing configs
const getLatestVersion = (configs: RouteConfig[]): string => {
  if (configs.length === 0) return 'v0.0.0';

  const versions = configs
    .map(c => c.tag)
    .filter(t => /^v?\d+\.\d+\.\d+$/.test(t))
    .sort((a, b) => {
      const parseVer = (v: string) => {
        const m = v.match(/^v?(\d+)\.(\d+)\.(\d+)$/);
        return m ? [parseInt(m[1]), parseInt(m[2]), parseInt(m[3])] : [0, 0, 0];
      };
      const [a1, a2, a3] = parseVer(a);
      const [b1, b2, b3] = parseVer(b);
      return b1 - a1 || b2 - a2 || b3 - a3;
    });

  return versions.length > 0 ? versions[0] : 'v0.0.0';
};

// Parse YAML to extract configuration (simplified parser)
const parseConfigYaml = (yaml: string): {
  strategy?: RoutingStrategy;
  targets?: RoutingTarget[];
  retry?: RetryConfig;
  timeoutSecs?: string;
  quota?: Partial<QuotaConfig>;
  guardrails?: Partial<GuardrailsConfig>;
  prompt?: Partial<PromptConfig>;
  transform?: Partial<TransformConfig>;
  cache?: Partial<CacheConfig>;
  logging?: Partial<LoggingConfig>;
} => {
  // This is a simplified parser - in production you'd use a proper YAML parser
  const result: ReturnType<typeof parseConfigYaml> = {};

  // Extract strategy
  const strategyMatch = yaml.match(/strategy:\s*(\w+)/);
  if (strategyMatch) {
    result.strategy = strategyMatch[1] as RoutingStrategy;
  }

  // Extract timeout
  const timeoutMatch = yaml.match(/timeout_secs:\s*(\d+)/);
  if (timeoutMatch) {
    result.timeoutSecs = timeoutMatch[1];
  }

  // Extract retry config
  const maxAttemptsMatch = yaml.match(/max_attempts:\s*(\d+)/);
  const backoffMatch = yaml.match(/backoff:\s*(\w+)/);
  const initialBackoffMatch = yaml.match(/initial_backoff_ms:\s*(\d+)/);
  if (maxAttemptsMatch || backoffMatch) {
    result.retry = {
      max_attempts: maxAttemptsMatch?.[1] || '3',
      initial_backoff_ms: initialBackoffMatch?.[1] || '1000',
      backoff: (backoffMatch?.[1] as 'exponential' | 'linear' | 'fixed') || 'exponential',
    };
  }

  // Parse targets
  const targetsSection = yaml.match(/targets:\s*\n((?:\s+-[^\n]+\n?(?:\s+[^\n]+\n?)*)*)/);
  if (targetsSection) {
    const targetMatches = [...targetsSection[1].matchAll(/provider_id:\s*"?([^"\n]+)"?\s*\n\s*model:\s*"?([^"\n]+)"?(?:\s*\n\s*weight:\s*(\d+))?/g)];
    if (targetMatches.length > 0) {
      result.targets = targetMatches.map((m, idx) => ({
        id: generateId('target'),
        provider_id: m[1].trim(),
        model: m[2].trim(),
        weight: m[3] ? parseInt(m[3]) : 100,
        priority: idx + 1,
      }));
    }
  }

  return result;
};

// ============================================================================
// Main Component
// ============================================================================

// TODO: Add unsaved changes detection (e.g., beforeunload warning, dirty-form tracking)
// to prevent users from accidentally navigating away with unsaved version configuration.
export function RouteVersionCreatePage() {
  const { id: routeId } = useParams<{ id: string }>();
  const [searchParams] = useSearchParams();
  const copyFromConfigId = searchParams.get('from');
  const navigate = useNavigate();
  const queryClient = useQueryClient();
  const { t } = useTranslation();

  // ─────────────────────────────────────────────────────────────────────────
  // Fetch Route
  // ─────────────────────────────────────────────────────────────────────────
  const { data: route, isLoading: routeLoading } = useQuery({
    queryKey: ['route', routeId],
    queryFn: () => routesApi.get(routeId!),
    enabled: !!routeId,
  });

  // ─────────────────────────────────────────────────────────────────────────
  // Version Control State
  // ─────────────────────────────────────────────────────────────────────────
  const [versionBump, setVersionBump] = useState<VersionBump>('patch');
  const [alias, setAlias] = useState('');  // Optional alias

  // Computed version tag based on bump type
  const computedVersion = useMemo(() => {
    if (!route?.configs) return 'v1.0.0';
    const latestVersion = getLatestVersion(route.configs);
    return bumpVersion(latestVersion, versionBump);
  }, [route?.configs, versionBump]);

  // ─────────────────────────────────────────────────────────────────────────
  // Routing State
  // ─────────────────────────────────────────────────────────────────────────
  const [strategy, setStrategy] = useState<RoutingStrategy>('single');
  const [targets, setTargets] = useState<RoutingTarget[]>([defaultTarget()]);
  const [semanticIntents, setSemanticIntents] = useState<SemanticIntent[]>([defaultIntent()]);
  const [smartOptimizeFor, setSmartOptimizeFor] = useState<'cost' | 'latency' | 'quality' | 'balanced'>('balanced');
  const [retry, setRetry] = useState<RetryConfig>(defaultRetry());
  const [timeoutSecs, setTimeoutSecs] = useState('60');

  // ─────────────────────────────────────────────────────────────────────────
  // Config State
  // ─────────────────────────────────────────────────────────────────────────
  const [quota, setQuota] = useState<QuotaConfig>(defaultQuota());
  const [guardrails, setGuardrails] = useState<GuardrailsConfig>(defaultGuardrails());
  const [prompt, setPrompt] = useState<PromptConfig>(defaultPrompt());
  const [transform, setTransform] = useState<TransformConfig>(defaultTransform());
  const [cache, setCache] = useState<CacheConfig>(defaultCache());
  const [logging, setLogging] = useState<LoggingConfig>(defaultLogging());

  // ─────────────────────────────────────────────────────────────────────────
  // Provider Models Cache
  // ─────────────────────────────────────────────────────────────────────────
  const [providerModels, setProviderModels] = useState<Record<string, ModelInfo[]>>({});
  const [loadingModels, setLoadingModels] = useState<Record<string, boolean>>({});
  const fetchedProvidersRef = useRef<Set<string>>(new Set());

  // ─────────────────────────────────────────────────────────────────────────
  // Fetch Providers
  // ─────────────────────────────────────────────────────────────────────────
  const { data: providersData, isLoading: providersLoading } = useQuery({
    queryKey: ['providers'],
    queryFn: () => providersApi.list(),
  });
  const providers = providersData?.data || [];

  // ─────────────────────────────────────────────────────────────────────────
  // Fetch Models
  // ─────────────────────────────────────────────────────────────────────────
  const fetchModelsForProvider = useCallback(async (providerId: string) => {
    if (!providerId) return;
    // Use ref to prevent duplicate fetches
    if (fetchedProvidersRef.current.has(providerId)) return;
    fetchedProvidersRef.current.add(providerId);

    setLoadingModels((prev) => ({ ...prev, [providerId]: true }));
    try {
      const result = await providersApi.listModels(providerId);
      setProviderModels((prev) => ({ ...prev, [providerId]: result.models }));
    } catch {
      setProviderModels((prev) => ({ ...prev, [providerId]: [] }));
      toast.error(t('routes.create.modelsLoadFailed'));
    } finally {
      setLoadingModels((prev) => ({ ...prev, [providerId]: false }));
    }
  }, []);

  const getModelsForProvider = useCallback((providerId: string): ModelInfo[] => {
    return providerModels[providerId] || [];
  }, [providerModels]);

  // ─────────────────────────────────────────────────────────────────────────
  // Initialize from existing config
  // ─────────────────────────────────────────────────────────────────────────
  useEffect(() => {
    if (!route?.configs) return;

    // Find config to copy from (either specified or active config)
    const sourceConfig = copyFromConfigId
      ? route.configs.find(c => c.id === copyFromConfigId)
      : route.configs.find(c => c.is_active) || route.configs[0];

    if (sourceConfig) {
      // Parse and apply the YAML config
      const parsed = parseConfigYaml(sourceConfig.config_yaml);

      if (parsed.strategy) setStrategy(parsed.strategy);
      if (parsed.targets && parsed.targets.length > 0) {
        setTargets(parsed.targets);
        // Fetch models for providers in targets
        parsed.targets.forEach(t => {
          if (t.provider_id) fetchModelsForProvider(t.provider_id);
        });
      }
      if (parsed.retry) setRetry(parsed.retry);
      if (parsed.timeoutSecs) setTimeoutSecs(parsed.timeoutSecs);
    }
  }, [route?.configs, copyFromConfigId, fetchModelsForProvider]);

  // ─────────────────────────────────────────────────────────────────────────
  // Create Mutation
  // ─────────────────────────────────────────────────────────────────────────
  const createMutation = useMutation({
    mutationFn: (data: CreateRouteConfigRequest) => routesApi.createConfig(routeId!, data),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['route', routeId] });
      queryClient.invalidateQueries({ queryKey: ['routes'] });
      toast.success(t('routes.configCreated'));
      navigate(`/gateway/routes/${routeId}`);
    },
    onError: (error: Error) => {
      toast.error(t('routes.configCreateFailed', { message: error.message }));
    },
  });

  // ─────────────────────────────────────────────────────────────────────────
  // Generate YAML
  // ─────────────────────────────────────────────────────────────────────────
  const generateYaml = useMemo((): string => {
    return generateConfigYaml({
      strategy, targets, semanticIntents, smartOptimizeFor,
      retry, timeoutSecs, quota, guardrails, prompt, transform, cache, logging,
    });
  }, [
    strategy,
    targets,
    semanticIntents,
    smartOptimizeFor,
    retry,
    timeoutSecs,
    quota,
    guardrails,
    prompt,
    transform,
    cache,
    logging,
  ]);

  // ─────────────────────────────────────────────────────────────────────────
  // Handlers
  // ─────────────────────────────────────────────────────────────────────────
  const handleFormSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    handleSubmit();
  };

  const handleSubmit = () => {
    if (!['semantic'].includes(strategy)) {
      const validTargets = targets.filter((t) => t.provider_id && t.model);
      if (validTargets.length === 0) {
        toast.error(t('routes.create.targetRequired'));
        return;
      }
    }

    if (strategy === 'semantic') {
      const validIntents = semanticIntents.filter((i) => i.pattern && i.provider_id && i.model);
      if (validIntents.length === 0) {
        toast.error(t('routes.create.intentRequired'));
        return;
      }
    }

    if (strategy === 'weighted') {
      const totalWeight = targets.reduce((sum, t) => sum + t.weight, 0);
      if (totalWeight !== 100) {
        toast.error(t('routes.create.weightError', { value: totalWeight }));
        return;
      }
    }

    const request: CreateRouteConfigRequest = {
      tag: computedVersion,
      strategy,
      config_yaml: generateYaml,
      metadata: alias.trim() ? { alias: alias.trim() } : undefined,
    };

    createMutation.mutate(request);
  };

  // ─────────────────────────────────────────────────────────────────────────
  // Render
  // ─────────────────────────────────────────────────────────────────────────
  if (routeLoading) {
    return (
      <div className="flex h-64 items-center justify-center">
        <Loader2 className="h-8 w-8 animate-spin text-primary-500" />
      </div>
    );
  }

  if (!route) {
    return (
      <div className="flex flex-col items-center justify-center py-16">
        <AlertCircle className="h-12 w-12 text-gray-400" />
        <h2 className="mt-4 text-lg font-medium text-gray-900 dark:text-white">{t('routes.notFound')}</h2>
        <Button className="mt-4" onClick={() => navigate('/gateway?tab=routes')}>
          {t('routes.backToRoutes')}
        </Button>
      </div>
    );
  }

  const sourceConfig = copyFromConfigId
    ? route.configs.find(c => c.id === copyFromConfigId)
    : route.configs.find(c => c.is_active);

  return (
    <div className="mx-auto max-w-7xl">
      <div className="grid grid-cols-1 gap-6 lg:grid-cols-5">
        {/* Main Form - 3 columns */}
        <div className="space-y-4 lg:col-span-3">
          {/* Header */}
          <div className="flex items-center gap-4">
            <button
              onClick={() => navigate(`/gateway/routes/${routeId}`)}
              className="rounded-lg p-2 text-gray-400 hover:bg-gray-100 hover:text-gray-600 dark:hover:bg-gray-800"
            >
              <ArrowLeft className="h-5 w-5" />
            </button>
            <div>
              <h1 className="text-2xl font-bold text-gray-900 dark:text-white">{t('routes.versionCreate.editConfiguration')}</h1>
              <p className="mt-1 text-sm text-gray-500">
                <span className="font-medium text-gray-700 dark:text-gray-300">{route.name}</span>
                {sourceConfig && (
                  <span className="ml-2 text-gray-400">
                    • {t('routes.versionCreate.basedOn', { tag: sourceConfig.tag })}
                  </span>
                )}
              </p>
            </div>
          </div>

          <form onSubmit={handleFormSubmit} className="space-y-4">
          {/* Version Control */}
          <Card>
            <div className="p-4">
              <div className="flex items-center gap-3 mb-4">
                <Tag className="h-5 w-5 text-gray-400" />
                <div>
                  <h2 className="font-medium text-gray-900 dark:text-white">{t('routes.versionCreate.version')}</h2>
                  <p className="text-sm text-gray-500">{t('routes.versionCreate.versionBumpQuestion')}</p>
                </div>
              </div>
              <div className="flex items-center gap-4">
                <div className="flex rounded-lg border border-gray-200 dark:border-gray-700 overflow-hidden">
                  {(['patch', 'minor', 'major'] as const).map((bump) => (
                    <button
                      key={bump}
                      type="button"
                      onClick={() => setVersionBump(bump)}
                      className={`px-4 py-2 text-sm font-medium transition-colors ${
                        versionBump === bump
                          ? 'bg-primary-500 text-white'
                          : 'bg-white text-gray-700 hover:bg-gray-50 dark:bg-gray-800 dark:text-gray-300 dark:hover:bg-gray-700'
                      }`}
                    >
                      {t(`routes.versionCreate.bump_${bump}`)}
                    </button>
                  ))}
                </div>
                <div className="flex items-center gap-2">
                  <span className="text-sm text-gray-500">→</span>
                  <code className="rounded-lg bg-gray-100 px-3 py-1.5 font-mono text-sm font-medium text-gray-900 dark:bg-gray-800 dark:text-white">
                    {computedVersion}
                  </code>
                </div>
              </div>
              <div className="mt-4">
                <Input
                  label={t('routes.versionCreate.aliasLabel')}
                  placeholder={t('routes.versionCreate.aliasPlaceholder')}
                  value={alias}
                  onChange={(e) => setAlias(e.target.value)}
                  hint={t('routes.versionCreate.aliasHint')}
                />
              </div>
            </div>
          </Card>

          <RouteConfigForm
            strategy={strategy}
            setStrategy={setStrategy}
            targets={targets}
            setTargets={setTargets}
            semanticIntents={semanticIntents}
            setSemanticIntents={setSemanticIntents}
            smartOptimizeFor={smartOptimizeFor}
            setSmartOptimizeFor={setSmartOptimizeFor}
            retry={retry}
            setRetry={setRetry}
            timeoutSecs={timeoutSecs}
            setTimeoutSecs={setTimeoutSecs}
            quota={quota}
            setQuota={setQuota}
            guardrails={guardrails}
            setGuardrails={setGuardrails}
            prompt={prompt}
            setPrompt={setPrompt}
            transform={transform}
            setTransform={setTransform}
            cache={cache}
            setCache={setCache}
            logging={logging}
            setLogging={setLogging}
            providers={providers}
            providersLoading={providersLoading}
            providerModels={providerModels}
            loadingModels={loadingModels}
            fetchModelsForProvider={fetchModelsForProvider}
            getModelsForProvider={getModelsForProvider}
            showCurrentModelOption
          />

          {/* Actions */}
          <div className="flex items-center justify-end gap-3 border-t border-gray-200 pt-6 dark:border-gray-700">
            <Button type="button" variant="secondary" onClick={() => navigate(`/gateway/routes/${routeId}`)}>{t('common.cancel')}</Button>
            <Button type="submit" loading={createMutation.isPending}>
              {t('routes.versionCreate.saveConfiguration')}
            </Button>
          </div>
          </form>
        </div>

        {/* Preview Panel - 2 columns */}
        <div className="lg:col-span-2">
          <div className="sticky top-6">
            <Card className="overflow-hidden">
              <div className="border-b border-gray-200 bg-gray-50 px-4 py-3 dark:border-gray-700 dark:bg-gray-800">
                <div className="flex items-center justify-between">
                  <h3 className="text-sm font-medium text-gray-700 dark:text-gray-300">{t('routes.create.configPreview')}</h3>
                  <code className="rounded bg-gray-200 px-2 py-0.5 text-xs text-gray-600 dark:bg-gray-700 dark:text-gray-400">
                    {computedVersion}
                    {alias && <span className="ml-1 text-gray-400">({alias})</span>}
                  </code>
                </div>
              </div>
              <div className="max-h-[calc(100vh-200px)] overflow-auto p-4">
                <pre className="whitespace-pre-wrap rounded-lg bg-gray-900 p-4 text-xs text-gray-100">
                  <code>{generateYaml}</code>
                </pre>
              </div>
            </Card>
          </div>
        </div>
      </div>
    </div>
  );
}
