import { useState, useMemo } from 'react';
import { useNavigate } from 'react-router-dom';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import {
  routesApi,
  providersApi,
  CreateRouteRequest,
  RoutingStrategy,
  Provider,
  ModelInfo,
} from '@/api/console';
import { Card, Button, Input } from '@/components/ui';
import {
  ArrowLeft,
} from 'lucide-react';
import toast from 'react-hot-toast';
import { useTranslation } from 'react-i18next';
import {
  RouteConfigForm,
  generateConfigYaml,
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
// Constants
// ============================================================================

const COMMON_TAGS = ['production', 'staging', 'internal', 'customer-facing', 'enterprise', 'dev', 'test', 'high-priority'];

// ============================================================================
// Main Component
// ============================================================================

// TODO: Add unsaved changes detection (e.g., beforeunload warning, dirty-form tracking)
// to prevent users from accidentally navigating away with unsaved route configuration.
export function RouteCreatePage() {
  const navigate = useNavigate();
  const queryClient = useQueryClient();
  const { t } = useTranslation();

  // ─────────────────────────────────────────────────────────────────────────
  // Basic Info State
  // ─────────────────────────────────────────────────────────────────────────
  const [name, setName] = useState('');
  const [description, setDescription] = useState('');
  const [tags, setTags] = useState<string[]>([]);
  const [tagInput, setTagInput] = useState('');
  // Auto-set initial version - not user-editable
  const configTag = 'v1.0.0';
  const [configAlias, setConfigAlias] = useState('');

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
  const fetchModelsForProvider = async (providerId: string) => {
    if (!providerId || providerModels[providerId] || loadingModels[providerId]) return;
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
  };

  // Get models for a provider, filtered by enabled_models if set
  const getModelsForProvider = (providerId: string): ModelInfo[] => {
    const allModels = providerModels[providerId] || [];

    // Find the provider to check enabled_models
    const provider = providers.find((p: Provider) => p.id === providerId);
    if (!provider) return allModels;

    // Check if provider has enabled_models configured
    const metadata = provider.metadata as { enabled_models?: string[] } | null;
    const enabledModels = metadata?.enabled_models;

    // If no enabled_models set, return all models
    if (!enabledModels || !Array.isArray(enabledModels) || enabledModels.length === 0) {
      return allModels;
    }

    // Filter to only enabled models
    const enabledSet = new Set(enabledModels);
    return allModels.filter((m) => enabledSet.has(m.id));
  };

  // ─────────────────────────────────────────────────────────────────────────
  // Create Mutation
  // ─────────────────────────────────────────────────────────────────────────
  const createMutation = useMutation({
    mutationFn: (data: CreateRouteRequest) => routesApi.create(data),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['routes'] });
      toast.success(t('routes.create.routeCreated'));
      navigate('/routes');
    },
    onError: (error: Error) => {
      toast.error(t('routes.create.createFailed', { message: error.message }));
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
    if (!name.trim()) {
      toast.error(t('routes.create.nameRequired'));
      return;
    }

    const trimmedName = name.trim();
    if (trimmedName.length < 2 || trimmedName.length > 63) {
      toast.error(t('routes.create.nameLengthError'));
      return;
    }
    const nameRegex = /^[a-z0-9][a-z0-9-]*[a-z0-9]$/;
    if (!nameRegex.test(trimmedName)) {
      toast.error(t('routes.create.nameFormatError'));
      return;
    }

    // Validate targets based on strategy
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

    const request: CreateRouteRequest = {
      name: name.trim(),
      description: description.trim() || undefined,
      tags: tags.length > 0 ? tags : undefined,
      initial_config: {
        tag: configTag,
        metadata: configAlias.trim() ? { alias: configAlias.trim() } : undefined,
        strategy,
        config_yaml: generateYaml,
      },
    };

    createMutation.mutate(request);
  };

  // ─────────────────────────────────────────────────────────────────────────
  // Render
  // ─────────────────────────────────────────────────────────────────────────
  return (
    <div className="mx-auto max-w-7xl">
      <div className="grid grid-cols-1 gap-6 lg:grid-cols-5">
        {/* Main Form - 3 columns */}
        <div className="space-y-4 lg:col-span-3">
          {/* Header */}
          <div className="flex items-center gap-4">
            <button
              onClick={() => navigate('/routes')}
              className="rounded-lg p-2 text-gray-400 hover:bg-gray-100 hover:text-gray-600 dark:hover:bg-gray-800"
            >
              <ArrowLeft className="h-5 w-5" />
            </button>
            <div>
              <h1 className="text-2xl font-bold text-gray-900 dark:text-white">{t('routes.createRoute')}</h1>
              <p className="mt-1 text-sm text-gray-500">{t('routes.create.subtitle')}</p>
            </div>
          </div>

          <form onSubmit={handleFormSubmit} className="space-y-4">

          {/* Basic Information */}
          <Card>
            <div className="space-y-4 p-4">
              <h2 className="text-lg font-semibold text-gray-900 dark:text-white">{t('routes.basicInfo')}</h2>
              <div className="grid gap-4 sm:grid-cols-2">
                <Input
                  label={t('routes.routeNameLabel')}
                  placeholder={t('routes.create.routeNamePlaceholder')}
                  value={name}
                  onChange={(e) => setName(e.target.value)}
                  hint={t('routes.create.routeNameHint')}
                  required
                />
                <Input
                  label={t('routes.create.versionAlias')}
                  placeholder={t('routes.create.versionAliasPlaceholder')}
                  value={configAlias}
                  onChange={(e) => setConfigAlias(e.target.value)}
                  hint={t('routes.create.versionAliasHint')}
                />
              </div>
              <div>
                <label className="mb-1 block text-sm font-medium text-gray-700 dark:text-gray-300">{t('routes.description')}</label>
                <textarea
                  placeholder={t('routes.create.descriptionPlaceholder')}
                  value={description}
                  onChange={(e) => setDescription(e.target.value)}
                  className="input min-h-[60px]"
                />
              </div>
              {/* Tags Input */}
              <div>
                <label className="mb-1 block text-sm font-medium text-gray-700 dark:text-gray-300">{t('routes.tags')}</label>
                <div className="space-y-2">
                  {/* Display current tags */}
                  {tags.length > 0 && (
                    <div className="flex flex-wrap gap-1.5">
                      {tags.map((tag) => (
                        <span
                          key={tag}
                          className="inline-flex items-center gap-1 rounded-full bg-primary-100 px-2.5 py-0.5 text-xs font-medium text-primary-700 dark:bg-primary-900/30 dark:text-primary-400"
                        >
                          {tag}
                          <button
                            type="button"
                            onClick={() => setTags(tags.filter((t) => t !== tag))}
                            className="ml-0.5 rounded-full p-0.5 hover:bg-primary-200 dark:hover:bg-primary-800"
                          >
                            <svg className="h-3 w-3" fill="none" viewBox="0 0 24 24" stroke="currentColor">
                              <path strokeLinecap="round" strokeLinejoin="round" strokeWidth={2} d="M6 18L18 6M6 6l12 12" />
                            </svg>
                          </button>
                        </span>
                      ))}
                    </div>
                  )}
                  {/* Tag input field */}
                  <div className="flex gap-2">
                    <input
                      type="text"
                      placeholder={t('routes.create.tagInputPlaceholder')}
                      value={tagInput}
                      onChange={(e) => setTagInput(e.target.value)}
                      onKeyDown={(e) => {
                        if (e.key === 'Enter') {
                          e.preventDefault();
                          const newTag = tagInput.trim().toLowerCase();
                          if (newTag && !tags.includes(newTag)) {
                            setTags([...tags, newTag]);
                            setTagInput('');
                          }
                        }
                      }}
                      className="input flex-1"
                    />
                    <Button
                      type="button"
                      variant="secondary"
                      onClick={() => {
                        const newTag = tagInput.trim().toLowerCase();
                        if (newTag && !tags.includes(newTag)) {
                          setTags([...tags, newTag]);
                          setTagInput('');
                        }
                      }}
                      disabled={!tagInput.trim()}
                    >
                      {t('common.add')}
                    </Button>
                  </div>
                  {/* Common tags suggestions */}
                  <div className="flex flex-wrap gap-1">
                    <span className="text-xs text-gray-500">{t('routes.create.commonTags')}:</span>
                    {COMMON_TAGS.filter((t) => !tags.includes(t)).slice(0, 6).map((tag) => (
                      <button
                        key={tag}
                        type="button"
                        onClick={() => setTags([...tags, tag])}
                        className="rounded border border-gray-200 bg-gray-50 px-2 py-0.5 text-xs text-gray-600 hover:border-primary-300 hover:bg-primary-50 hover:text-primary-700 dark:border-gray-700 dark:bg-gray-800 dark:text-gray-400 dark:hover:border-primary-600 dark:hover:bg-primary-900/20 dark:hover:text-primary-400"
                      >
                        + {tag}
                      </button>
                    ))}
                  </div>
                </div>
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
          />

          {/* Actions */}
          <div className="flex items-center justify-end gap-3 border-t border-gray-200 pt-6 dark:border-gray-700">
            <Button type="button" variant="secondary" onClick={() => navigate('/routes')}>{t('common.cancel')}</Button>
            <Button type="submit" loading={createMutation.isPending}>{t('routes.createRoute')}</Button>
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
                  <span className="rounded bg-gray-200 px-2 py-0.5 text-xs text-gray-600 dark:bg-gray-700 dark:text-gray-400">YAML</span>
                </div>
              </div>
              <div className="max-h-[calc(100vh-200px)] overflow-auto p-4">
                <pre className="whitespace-pre-wrap rounded-lg bg-gray-900 p-4 text-xs text-gray-100">
                  <code>{generateYaml}</code>
                </pre>
              </div>
              {name && (
                <div className="border-t border-gray-200 p-4 dark:border-gray-700">
                  <h4 className="mb-2 text-xs font-medium uppercase tracking-wide text-gray-500">{t('routes.apiUsage')}</h4>
                  <pre className="overflow-x-auto rounded-lg bg-gray-100 p-3 text-xs dark:bg-gray-800">
                    <code className="text-gray-700 dark:text-gray-300">
{`curl https://api.orthic.io/v1/chat/completions \\
  -H "Authorization: Bearer $API_KEY" \\
  -d '{"model": "${name}", "messages": [...]}'`}
                    </code>
                  </pre>
                </div>
              )}
            </Card>
          </div>
        </div>
      </div>
    </div>
  );
}
