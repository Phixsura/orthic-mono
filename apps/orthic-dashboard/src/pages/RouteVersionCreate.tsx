import { useState, useMemo, useEffect, useCallback, useRef } from 'react';
import { useNavigate, useParams, useSearchParams } from 'react-router-dom';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import {
  routesApi,
  providersApi,
  CreateRouteConfigRequest,
  RoutingStrategy,
  Provider,
  ModelInfo,
  RouteConfig,
} from '@/api/console';
import { Card, Button, Input } from '@/components/ui';
import {
  ArrowLeft,
  Plus,
  Trash2,
  AlertCircle,
  Loader2,
  GripVertical,
  ChevronDown,
  ChevronRight,
  Shield,
  Clock,
  FileText,
  Repeat,
  Database,
  ScrollText,
  Zap,
  Tag,
} from 'lucide-react';
import toast from 'react-hot-toast';
import { useTranslation } from 'react-i18next';

// ============================================================================
// Types
// ============================================================================

interface RoutingTarget {
  id: string;
  provider_id: string;
  model: string;
  weight: number;
  priority: number;
}

interface SemanticIntent {
  id: string;
  pattern: string;
  description: string;
  provider_id: string;
  model: string;
}

interface QuotaConfig {
  rpm: string;
  tpm: string;
  rpd: string;
  tpd: string;
  budget_daily_usd: string;
  budget_monthly_usd: string;
  budget_alert_threshold: string;
  budget_action: 'alert' | 'block';
  max_concurrent: string;
  queue_size: string;
}

interface GuardrailsConfig {
  input_pii_enabled: boolean;
  input_pii_action: 'block' | 'mask' | 'log_only';
  input_pii_types: string[];
  input_injection_enabled: boolean;
  input_injection_action: 'block' | 'log_only';
  input_sensitive_words_enabled: boolean;
  input_sensitive_words_action: 'block' | 'mask';
  input_sensitive_categories: string[];
  output_pii_enabled: boolean;
  output_pii_action: 'mask' | 'log_only';
  output_content_filter_enabled: boolean;
  output_content_filter_categories: string[];
}

interface PromptConfig {
  system_prompt_mode: 'prepend' | 'replace' | 'merge' | 'user_only';
  system_prompt_template: string;
  allow_user_override: boolean;
  max_user_length: string;
}

interface TransformConfig {
  request_temperature: string;
  request_max_tokens: string;
  request_top_p: string;
  request_max_messages: string;
  request_truncate_strategy: 'tail' | 'head' | 'middle';
  response_normalize: boolean;
}

interface CacheConfig {
  exact_enabled: boolean;
  exact_ttl_secs: string;
  semantic_enabled: boolean;
  semantic_similarity_threshold: string;
  semantic_ttl_secs: string;
  exclude_stream: boolean;
}

interface LoggingConfig {
  enabled: boolean;
  level: 'full' | 'minimal' | 'none';
  record_request_body: boolean;
  record_response_body: boolean;
  redact_pii: boolean;
  sampling_rate: string;
}

interface RetryConfig {
  max_attempts: string;
  initial_backoff_ms: string;
  backoff: 'fixed' | 'exponential' | 'linear';
}

type VersionBump = 'patch' | 'minor' | 'major';

// ============================================================================
// Constants
// ============================================================================

const STRATEGY_OPTIONS: { value: RoutingStrategy; labelKey: string; descriptionKey: string; icon: string }[] = [
  { value: 'single', labelKey: 'routes.create.strategySingle', descriptionKey: 'routes.create.strategySingleDesc', icon: '1' },
  { value: 'fallback', labelKey: 'routes.create.strategyFallback', descriptionKey: 'routes.create.strategyFallbackDesc', icon: 'F' },
  { value: 'weighted', labelKey: 'routes.create.strategyWeighted', descriptionKey: 'routes.create.strategyWeightedDesc', icon: 'W' },
  { value: 'round_robin', labelKey: 'routes.create.strategyRoundRobin', descriptionKey: 'routes.create.strategyRoundRobinDesc', icon: 'R' },
  { value: 'semantic', labelKey: 'routes.create.strategySemantic', descriptionKey: 'routes.create.strategySemanticDesc', icon: 'S' },
  { value: 'smart', labelKey: 'routes.create.strategySmart', descriptionKey: 'routes.create.strategySmartDesc', icon: 'A' },
];

const PII_TYPES = ['email', 'phone', 'id_card', 'credit_card', 'address', 'name', 'ssn'];

// ============================================================================
// Helpers
// ============================================================================

let idCounter = 0;
const generateId = (prefix: string) => `${prefix}_${++idCounter}`;

const defaultTarget = (): RoutingTarget => ({
  id: generateId('target'),
  provider_id: '',
  model: '',
  weight: 100,
  priority: 1,
});

const defaultIntent = (): SemanticIntent => ({
  id: generateId('intent'),
  pattern: '',
  description: '',
  provider_id: '',
  model: '',
});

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
// Collapsible Section Component
// ============================================================================

function Section({
  title,
  description,
  icon: Icon,
  defaultOpen = false,
  children,
  badge,
}: {
  title: string;
  description: string;
  icon: React.ElementType;
  defaultOpen?: boolean;
  children: React.ReactNode;
  badge?: string;
}) {
  const [isOpen, setIsOpen] = useState(defaultOpen);

  return (
    <Card className="overflow-hidden">
      <button
        type="button"
        onClick={() => setIsOpen(!isOpen)}
        className="flex w-full items-center justify-between p-4 text-left"
      >
        <div className="flex items-center gap-3">
          <div className="flex h-8 w-8 items-center justify-center rounded-lg bg-gray-100 dark:bg-gray-800">
            <Icon className="h-4 w-4 text-gray-600 dark:text-gray-400" />
          </div>
          <div>
            <div className="flex items-center gap-2">
              <h3 className="font-medium text-gray-900 dark:text-white">{title}</h3>
              {badge && (
                <span className="rounded-full bg-primary-100 px-2 py-0.5 text-xs font-medium text-primary-700 dark:bg-primary-900/30 dark:text-primary-400">
                  {badge}
                </span>
              )}
            </div>
            <p className="text-sm text-gray-500">{description}</p>
          </div>
        </div>
        {isOpen ? (
          <ChevronDown className="h-5 w-5 text-gray-400" />
        ) : (
          <ChevronRight className="h-5 w-5 text-gray-400" />
        )}
      </button>
      {isOpen && <div className="border-t border-gray-200 p-4 dark:border-gray-700">{children}</div>}
    </Card>
  );
}

// ============================================================================
// Main Component
// ============================================================================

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
  const [retry, setRetry] = useState<RetryConfig>({ max_attempts: '3', initial_backoff_ms: '1000', backoff: 'exponential' });
  const [timeoutSecs, setTimeoutSecs] = useState('60');

  // ─────────────────────────────────────────────────────────────────────────
  // Quota State
  // ─────────────────────────────────────────────────────────────────────────
  const [quota, setQuota] = useState<QuotaConfig>({
    rpm: '',
    tpm: '',
    rpd: '',
    tpd: '',
    budget_daily_usd: '',
    budget_monthly_usd: '',
    budget_alert_threshold: '0.8',
    budget_action: 'alert',
    max_concurrent: '',
    queue_size: '',
  });

  // ─────────────────────────────────────────────────────────────────────────
  // Guardrails State
  // ─────────────────────────────────────────────────────────────────────────
  const [guardrails, setGuardrails] = useState<GuardrailsConfig>({
    input_pii_enabled: false,
    input_pii_action: 'mask',
    input_pii_types: [],
    input_injection_enabled: false,
    input_injection_action: 'block',
    input_sensitive_words_enabled: false,
    input_sensitive_words_action: 'block',
    input_sensitive_categories: [],
    output_pii_enabled: false,
    output_pii_action: 'mask',
    output_content_filter_enabled: false,
    output_content_filter_categories: [],
  });

  // ─────────────────────────────────────────────────────────────────────────
  // Prompt State
  // ─────────────────────────────────────────────────────────────────────────
  const [prompt, setPrompt] = useState<PromptConfig>({
    system_prompt_mode: 'prepend',
    system_prompt_template: '',
    allow_user_override: true,
    max_user_length: '2000',
  });

  // ─────────────────────────────────────────────────────────────────────────
  // Transform State
  // ─────────────────────────────────────────────────────────────────────────
  const [transform, setTransform] = useState<TransformConfig>({
    request_temperature: '',
    request_max_tokens: '',
    request_top_p: '',
    request_max_messages: '',
    request_truncate_strategy: 'tail',
    response_normalize: false,
  });

  // ─────────────────────────────────────────────────────────────────────────
  // Cache State
  // ─────────────────────────────────────────────────────────────────────────
  const [cache, setCache] = useState<CacheConfig>({
    exact_enabled: false,
    exact_ttl_secs: '3600',
    semantic_enabled: false,
    semantic_similarity_threshold: '0.92',
    semantic_ttl_secs: '86400',
    exclude_stream: true,
  });

  // ─────────────────────────────────────────────────────────────────────────
  // Logging State
  // ─────────────────────────────────────────────────────────────────────────
  const [logging, setLogging] = useState<LoggingConfig>({
    enabled: true,
    level: 'full',
    record_request_body: true,
    record_response_body: true,
    redact_pii: true,
    sampling_rate: '1.0',
  });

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
    const lines: string[] = [];

    lines.push('routing:');
    lines.push(`  strategy: ${strategy}`);

    if (!['semantic', 'smart'].includes(strategy)) {
      const validTargets = targets.filter((t) => t.provider_id && t.model);
      if (validTargets.length > 0) {
        lines.push('  targets:');
        validTargets.forEach((target) => {
          lines.push(`    - provider_id: "${target.provider_id}"`);
          lines.push(`      model: "${target.model}"`);
          if (strategy === 'weighted') {
            lines.push(`      weight: ${target.weight}`);
          }
        });
      }
    }

    if (strategy === 'semantic') {
      const validIntents = semanticIntents.filter((i) => i.pattern && i.provider_id && i.model);
      if (validIntents.length > 0) {
        lines.push('  targets:');
        validIntents.forEach((intent) => {
          lines.push(`    - provider_id: "${intent.provider_id}"`);
          lines.push(`      model: "${intent.model}"`);
        });
        lines.push('  semantic:');
        lines.push('    intents:');
        validIntents.forEach((intent) => {
          lines.push(`      - pattern: "${intent.pattern}"`);
          if (intent.description) {
            lines.push(`        description: "${intent.description}"`);
          }
          lines.push('        target:');
          lines.push(`          provider_id: "${intent.provider_id}"`);
          lines.push(`          model: "${intent.model}"`);
        });
      }
    }

    if (strategy === 'smart') {
      const validCandidates = targets.filter((t) => t.provider_id && t.model);
      if (validCandidates.length > 0) {
        lines.push('  targets:');
        validCandidates.forEach((t) => {
          lines.push(`    - provider_id: "${t.provider_id}"`);
          lines.push(`      model: "${t.model}"`);
        });
        lines.push('  smart:');
        lines.push(`    optimize_for: ${smartOptimizeFor}`);
      }
    }

    if (retry.max_attempts) {
      lines.push('  retry:');
      lines.push(`    max_attempts: ${retry.max_attempts}`);
      lines.push(`    initial_backoff_ms: ${retry.initial_backoff_ms || 1000}`);
      lines.push(`    backoff: ${retry.backoff}`);
    }

    if (timeoutSecs) {
      lines.push(`  timeout_secs: ${timeoutSecs}`);
    }

    const hasQuota = quota.rpm || quota.tpm || quota.rpd || quota.tpd || quota.budget_daily_usd || quota.max_concurrent;
    if (hasQuota) {
      lines.push('');
      lines.push('quota:');
      if (quota.rpm) lines.push(`  rpm: ${quota.rpm}`);
      if (quota.tpm) lines.push(`  tpm: ${quota.tpm}`);
      if (quota.rpd) lines.push(`  rpd: ${quota.rpd}`);
      if (quota.tpd) lines.push(`  tpd: ${quota.tpd}`);
      if (quota.budget_daily_usd || quota.budget_monthly_usd) {
        lines.push('  budget:');
        if (quota.budget_daily_usd) lines.push(`    daily_usd: ${quota.budget_daily_usd}`);
        if (quota.budget_monthly_usd) lines.push(`    monthly_usd: ${quota.budget_monthly_usd}`);
        lines.push(`    alert_threshold: ${quota.budget_alert_threshold}`);
        lines.push(`    action: ${quota.budget_action}`);
      }
      if (quota.max_concurrent) {
        lines.push('  concurrency:');
        lines.push(`    max_concurrent: ${quota.max_concurrent}`);
        if (quota.queue_size) lines.push(`    queue_size: ${quota.queue_size}`);
      }
    }

    const hasInputGuardrails =
      guardrails.input_pii_enabled || guardrails.input_injection_enabled || guardrails.input_sensitive_words_enabled;
    const hasOutputGuardrails = guardrails.output_pii_enabled || guardrails.output_content_filter_enabled;
    if (hasInputGuardrails || hasOutputGuardrails) {
      lines.push('');
      lines.push('guardrails:');
      if (hasInputGuardrails) {
        lines.push('  input:');
        if (guardrails.input_pii_enabled) {
          lines.push('    pii:');
          lines.push('      enabled: true');
          lines.push(`      action: ${guardrails.input_pii_action}`);
          if (guardrails.input_pii_types.length > 0) {
            lines.push(`      types: [${guardrails.input_pii_types.join(', ')}]`);
          }
        }
        if (guardrails.input_injection_enabled) {
          lines.push('    injection:');
          lines.push('      enabled: true');
          lines.push(`      action: ${guardrails.input_injection_action}`);
        }
        if (guardrails.input_sensitive_words_enabled) {
          lines.push('    sensitive_words:');
          lines.push('      enabled: true');
          lines.push(`      action: ${guardrails.input_sensitive_words_action}`);
          if (guardrails.input_sensitive_categories.length > 0) {
            lines.push(`      builtin_categories: [${guardrails.input_sensitive_categories.join(', ')}]`);
          }
        }
      }
      if (hasOutputGuardrails) {
        lines.push('  output:');
        if (guardrails.output_pii_enabled) {
          lines.push('    pii:');
          lines.push('      enabled: true');
          lines.push(`      action: ${guardrails.output_pii_action}`);
        }
        if (guardrails.output_content_filter_enabled) {
          lines.push('    content_filter:');
          lines.push('      enabled: true');
          if (guardrails.output_content_filter_categories.length > 0) {
            lines.push(`      block_categories: [${guardrails.output_content_filter_categories.join(', ')}]`);
          }
        }
      }
    }

    if (prompt.system_prompt_template) {
      lines.push('');
      lines.push('prompt:');
      lines.push('  system_prompt:');
      lines.push(`    mode: ${prompt.system_prompt_mode}`);
      lines.push('    template: |');
      prompt.system_prompt_template.split('\n').forEach((line) => {
        lines.push(`      ${line}`);
      });
      lines.push(`    allow_user_override: ${prompt.allow_user_override}`);
      lines.push(`    max_user_length: ${prompt.max_user_length}`);
    }

    const hasTransform =
      transform.request_temperature ||
      transform.request_max_tokens ||
      transform.request_max_messages ||
      transform.response_normalize;
    if (hasTransform) {
      lines.push('');
      lines.push('transform:');
      if (transform.request_temperature || transform.request_max_tokens || transform.request_max_messages) {
        lines.push('  request:');
        if (transform.request_temperature || transform.request_max_tokens || transform.request_top_p) {
          lines.push('    params:');
          if (transform.request_temperature) lines.push(`      temperature: ${transform.request_temperature}`);
          if (transform.request_max_tokens) lines.push(`      max_tokens: ${transform.request_max_tokens}`);
          if (transform.request_top_p) lines.push(`      top_p: ${transform.request_top_p}`);
        }
        if (transform.request_max_messages) {
          lines.push('    messages:');
          lines.push(`      max_messages: ${transform.request_max_messages}`);
          lines.push(`      truncate_strategy: ${transform.request_truncate_strategy}`);
        }
      }
      if (transform.response_normalize) {
        lines.push('  response:');
        lines.push('    normalize: true');
      }
    }

    if (cache.exact_enabled || cache.semantic_enabled) {
      lines.push('');
      lines.push('cache:');
      if (cache.exact_enabled) {
        lines.push('  exact:');
        lines.push('    enabled: true');
        lines.push(`    ttl_secs: ${cache.exact_ttl_secs}`);
      }
      if (cache.semantic_enabled) {
        lines.push('  semantic:');
        lines.push('    enabled: true');
        lines.push(`    similarity_threshold: ${cache.semantic_similarity_threshold}`);
        lines.push(`    ttl_secs: ${cache.semantic_ttl_secs}`);
      }
      if (cache.exclude_stream) {
        lines.push('  exclude:');
        lines.push('    when:');
        lines.push('      stream: true');
      }
    }

    if (logging.enabled) {
      lines.push('');
      lines.push('logging:');
      lines.push(`  enabled: ${logging.enabled}`);
      lines.push(`  level: ${logging.level}`);
      lines.push('  record:');
      lines.push(`    request_body: ${logging.record_request_body}`);
      lines.push(`    response_body: ${logging.record_response_body}`);
      if (logging.redact_pii) {
        lines.push('  redact:');
        lines.push('    pii: true');
      }
      if (logging.sampling_rate !== '1.0') {
        lines.push('  sampling:');
        lines.push(`    rate: ${logging.sampling_rate}`);
      }
    }

    return lines.join('\n');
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

  // Target management
  const addTarget = () => setTargets([...targets, defaultTarget()]);
  const removeTarget = (id: string) => targets.length > 1 && setTargets(targets.filter((t) => t.id !== id));
  const updateTarget = (id: string, field: keyof RoutingTarget, value: string | number) => {
    setTargets(
      targets.map((t) => {
        if (t.id !== id) return t;
        const updated = { ...t, [field]: value };
        if (field === 'provider_id') {
          updated.model = '';
          if (value) fetchModelsForProvider(value as string);
        }
        return updated;
      })
    );
  };

  // Intent management
  const addIntent = () => setSemanticIntents([...semanticIntents, defaultIntent()]);
  const removeIntent = (id: string) =>
    semanticIntents.length > 1 && setSemanticIntents(semanticIntents.filter((i) => i.id !== id));
  const updateIntent = (id: string, field: keyof SemanticIntent, value: string) => {
    setSemanticIntents(
      semanticIntents.map((i) => {
        if (i.id !== id) return i;
        const updated = { ...i, [field]: value };
        if (field === 'provider_id') {
          updated.model = '';
          if (value) fetchModelsForProvider(value);
        }
        return updated;
      })
    );
  };

  const distributeWeights = () => {
    const count = targets.length;
    const baseWeight = Math.floor(100 / count);
    const remainder = 100 - baseWeight * count;
    setTargets(targets.map((t, i) => ({ ...t, weight: i === 0 ? baseWeight + remainder : baseWeight })));
  };

  const weightTotal = useMemo(() => targets.reduce((sum, t) => sum + t.weight, 0), [targets]);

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

          {/* 1. Routing Strategy */}
          <Section
            title={t('routes.create.routingStrategy')}
            description={t('routes.create.routingStrategyDesc')}
            icon={Zap}
            defaultOpen
            badge={t('routes.create.required')}
          >
            {/* Strategy Selection */}
            <div className="mb-6">
              <label className="mb-2 block text-sm font-medium text-gray-700 dark:text-gray-300">{t('routes.strategyLabel')}</label>
              <div className="grid grid-cols-2 gap-2 sm:grid-cols-3">
                {STRATEGY_OPTIONS.map((opt) => (
                  <button
                    key={opt.value}
                    type="button"
                    onClick={() => setStrategy(opt.value)}
                    className={`flex flex-col rounded-lg border p-3 text-left transition-all ${
                      strategy === opt.value
                        ? 'border-primary-500 bg-primary-50 ring-1 ring-primary-500 dark:border-primary-600 dark:bg-primary-900/20'
                        : 'border-gray-200 hover:border-gray-300 dark:border-gray-700'
                    }`}
                  >
                    <div className="flex items-center gap-2">
                      <span className="flex h-6 w-6 items-center justify-center rounded bg-gray-200 text-xs font-bold dark:bg-gray-700">
                        {opt.icon}
                      </span>
                      <span className="font-medium text-gray-900 dark:text-white">{t(opt.labelKey)}</span>
                    </div>
                    <span className="mt-1 text-xs text-gray-500">{t(opt.descriptionKey)}</span>
                  </button>
                ))}
              </div>
            </div>

            {/* Targets */}
            {!['semantic'].includes(strategy) && (
              <div className="space-y-3">
                <div className="flex items-center justify-between">
                  <label className="text-sm font-medium text-gray-700 dark:text-gray-300">
                    {strategy === 'fallback' ? t('routes.create.fallbackChain') : strategy === 'smart' ? t('routes.create.candidateModels') : t('routes.create.targets')}
                  </label>
                  {strategy === 'weighted' && (
                    <button type="button" onClick={distributeWeights} className="text-sm text-primary-600 hover:text-primary-700">
                      {t('routes.create.distributeEvenly')}
                    </button>
                  )}
                </div>

                {targets.map((target, idx) => (
                  <div key={target.id} className="rounded-lg border border-gray-200 bg-gray-50/50 p-3 dark:border-gray-700 dark:bg-gray-800/50">
                    {strategy === 'fallback' && (
                      <div className="mb-2 flex items-center gap-2">
                        <GripVertical className="h-4 w-4 text-gray-400" />
                        <span className="text-xs font-medium text-gray-500">
                          {idx === 0 ? t('routes.create.primary') : t('routes.create.fallbackN', { num: idx })}
                        </span>
                      </div>
                    )}
                    <div className="flex items-start gap-2">
                      <div className="flex-1">
                        <select
                          value={target.provider_id}
                          onChange={(e) => updateTarget(target.id, 'provider_id', e.target.value)}
                          className="input text-sm"
                          disabled={providersLoading}
                        >
                          <option value="">{t('routes.create.providerPlaceholder')}</option>
                          {providers.map((p: Provider) => (
                            <option key={p.id} value={p.id}>
                              {p.name} ({p.provider_type})
                            </option>
                          ))}
                        </select>
                      </div>
                      <div className="flex-1">
                        <div className="relative">
                          <select
                            value={target.model}
                            onChange={(e) => updateTarget(target.id, 'model', e.target.value)}
                            className="input text-sm"
                            disabled={!target.provider_id || loadingModels[target.provider_id]}
                          >
                            <option value="">{loadingModels[target.provider_id] ? t('common.loading') : t('routes.create.selectModel')}</option>
                            {/* Show current value if not in list */}
                            {target.model && !getModelsForProvider(target.provider_id).some(m => m.id === target.model) && (
                              <option value={target.model}>{target.model} ({t('routes.versionCreate.current')})</option>
                            )}
                            {getModelsForProvider(target.provider_id).map((m) => (
                              <option key={m.id} value={m.id}>
                                {m.name || m.id}
                              </option>
                            ))}
                          </select>
                          {loadingModels[target.provider_id] && (
                            <Loader2 className="absolute right-8 top-1/2 h-4 w-4 -translate-y-1/2 animate-spin text-gray-400" />
                          )}
                        </div>
                      </div>
                      {strategy === 'weighted' && (
                        <div className="w-16">
                          <div className="relative">
                            <input
                              type="number"
                              min="0"
                              max="100"
                              value={target.weight}
                              onChange={(e) => updateTarget(target.id, 'weight', parseInt(e.target.value) || 0)}
                              className="input pr-5 text-center text-sm"
                            />
                            <span className="absolute right-2 top-1/2 -translate-y-1/2 text-xs text-gray-400">%</span>
                          </div>
                        </div>
                      )}
                      <button
                        type="button"
                        onClick={() => removeTarget(target.id)}
                        disabled={targets.length === 1}
                        className="mt-1 rounded p-1 text-gray-400 hover:bg-error-50 hover:text-error-600 disabled:opacity-50 dark:hover:bg-error-900/20"
                      >
                        <Trash2 className="h-4 w-4" />
                      </button>
                    </div>
                    {target.provider_id && !loadingModels[target.provider_id] && getModelsForProvider(target.provider_id).length === 0 && (
                      <p className="mt-2 flex items-center gap-1 text-xs text-warning-600">
                        <AlertCircle className="h-3 w-3" /> {t('routes.create.noModelsFound')}
                      </p>
                    )}
                  </div>
                ))}

                {(strategy !== 'single' || targets.length === 0) && (
                  <Button type="button" variant="secondary" onClick={addTarget} icon={<Plus className="h-4 w-4" />} className="w-full">
                    {strategy === 'fallback' ? t('routes.create.addFallback') : strategy === 'smart' ? t('routes.create.addCandidate') : t('routes.create.addTarget')}
                  </Button>
                )}

                {strategy === 'weighted' && (
                  <div className={`rounded-lg p-2 text-sm ${weightTotal === 100 ? 'bg-success-50 text-success-700 dark:bg-success-900/20' : 'bg-warning-50 text-warning-700 dark:bg-warning-900/20'}`}>
                    {weightTotal === 100 ? t('routes.create.weightTotalOk') : <><AlertCircle className="mr-1 inline h-4 w-4" />{t('routes.create.weightTotalError', { value: weightTotal })}</>}
                  </div>
                )}
              </div>
            )}

            {/* Semantic Intents */}
            {strategy === 'semantic' && (
              <div className="space-y-3">
                <label className="text-sm font-medium text-gray-700 dark:text-gray-300">{t('routes.create.intentRules')}</label>
                {semanticIntents.map((intent) => (
                  <div key={intent.id} className="rounded-lg border border-gray-200 bg-gray-50/50 p-3 dark:border-gray-700 dark:bg-gray-800/50">
                    <div className="grid gap-2 sm:grid-cols-2">
                      <Input
                        label={t('routes.create.patternRegex')}
                        placeholder={t('routes.semanticPlaceholder')}
                        value={intent.pattern}
                        onChange={(e) => updateIntent(intent.id, 'pattern', e.target.value)}
                      />
                      <Input
                        label={t('routes.description')}
                        placeholder={t('routes.create.intentDescPlaceholder')}
                        value={intent.description}
                        onChange={(e) => updateIntent(intent.id, 'description', e.target.value)}
                      />
                    </div>
                    <div className="mt-2 flex items-start gap-2">
                      <div className="flex-1">
                        <select
                          value={intent.provider_id}
                          onChange={(e) => updateIntent(intent.id, 'provider_id', e.target.value)}
                          className="input text-sm"
                        >
                          <option value="">{t('routes.create.providerPlaceholder')}</option>
                          {providers.map((p: Provider) => (
                            <option key={p.id} value={p.id}>{p.name}</option>
                          ))}
                        </select>
                      </div>
                      <div className="flex-1">
                        <select
                          value={intent.model}
                          onChange={(e) => updateIntent(intent.id, 'model', e.target.value)}
                          className="input text-sm"
                          disabled={!intent.provider_id}
                        >
                          <option value="">{t('routes.create.selectModel')}</option>
                          {intent.model && !getModelsForProvider(intent.provider_id).some(m => m.id === intent.model) && (
                            <option value={intent.model}>{intent.model} ({t('routes.versionCreate.current')})</option>
                          )}
                          {getModelsForProvider(intent.provider_id).map((m) => (
                            <option key={m.id} value={m.id}>{m.name || m.id}</option>
                          ))}
                        </select>
                      </div>
                      <button type="button" onClick={() => removeIntent(intent.id)} disabled={semanticIntents.length === 1} className="mt-1 rounded p-1 text-gray-400 hover:text-error-600 disabled:opacity-50">
                        <Trash2 className="h-4 w-4" />
                      </button>
                    </div>
                  </div>
                ))}
                <Button type="button" variant="secondary" onClick={addIntent} icon={<Plus className="h-4 w-4" />} className="w-full">
                  {t('routes.create.addIntentRule')}
                </Button>
              </div>
            )}

            {/* Smart optimization */}
            {strategy === 'smart' && (
              <div className="mt-4">
                <label className="mb-2 block text-sm font-medium text-gray-700 dark:text-gray-300">{t('routes.create.optimizeFor')}</label>
                <div className="grid grid-cols-2 lg:grid-cols-4 gap-2">
                  {(['cost', 'latency', 'quality', 'balanced'] as const).map((opt) => (
                    <button
                      key={opt}
                      type="button"
                      onClick={() => setSmartOptimizeFor(opt)}
                      className={`rounded-lg border p-2 text-sm ${smartOptimizeFor === opt ? 'border-primary-500 bg-primary-50 dark:bg-primary-900/20' : 'border-gray-200 dark:border-gray-700'}`}
                    >
                      {t(`routes.create.optimize.${opt}`)}
                    </button>
                  ))}
                </div>
              </div>
            )}

            {/* Retry & Timeout */}
            <div className="mt-4 grid gap-4 grid-cols-2 lg:grid-cols-4">
              <Input
                label={t('routes.create.timeoutSec')}
                type="number"
                value={timeoutSecs}
                onChange={(e) => setTimeoutSecs(e.target.value)}
              />
              <Input
                label={t('routes.create.maxAttempts')}
                type="number"
                value={retry.max_attempts}
                onChange={(e) => setRetry({ ...retry, max_attempts: e.target.value })}
              />
              <Input
                label={t('routes.create.initialBackoff')}
                type="number"
                value={retry.initial_backoff_ms}
                onChange={(e) => setRetry({ ...retry, initial_backoff_ms: e.target.value })}
              />
              <div>
                <label className="mb-1 block text-sm font-medium text-gray-700 dark:text-gray-300">{t('routes.create.backoff')}</label>
                <select value={retry.backoff} onChange={(e) => setRetry({ ...retry, backoff: e.target.value as 'fixed' | 'exponential' | 'linear' })} className="input">
                  <option value="exponential">{t('routes.create.backoffExponential')}</option>
                  <option value="linear">{t('routes.create.backoffLinear')}</option>
                  <option value="fixed">{t('routes.create.backoffFixed')}</option>
                </select>
              </div>
            </div>
          </Section>

          {/* 2. Quota */}
          <Section title={t('routes.create.quotaRateLimits')} description={t('routes.create.quotaRateLimitsDesc')} icon={Clock}>
            <div className="grid gap-4 sm:grid-cols-2">
              <Input label={t('routes.create.rpm')} type="number" placeholder="e.g., 60" value={quota.rpm} onChange={(e) => setQuota({ ...quota, rpm: e.target.value })} />
              <Input label={t('routes.create.tpm')} type="number" placeholder="e.g., 100000" value={quota.tpm} onChange={(e) => setQuota({ ...quota, tpm: e.target.value })} />
              <Input label={t('routes.create.rpd')} type="number" placeholder="e.g., 10000" value={quota.rpd} onChange={(e) => setQuota({ ...quota, rpd: e.target.value })} />
              <Input label={t('routes.create.tpd')} type="number" placeholder="e.g., 10000000" value={quota.tpd} onChange={(e) => setQuota({ ...quota, tpd: e.target.value })} />
            </div>
            <div className="mt-4 border-t border-gray-200 pt-4 dark:border-gray-700">
              <h4 className="mb-3 text-sm font-medium text-gray-700 dark:text-gray-300">{t('routes.create.budget')}</h4>
              <div className="grid gap-4 sm:grid-cols-2">
                <Input label={t('routes.create.dailyLimitUsd')} type="number" placeholder="e.g., 100" value={quota.budget_daily_usd} onChange={(e) => setQuota({ ...quota, budget_daily_usd: e.target.value })} />
                <Input label={t('routes.create.monthlyLimitUsd')} type="number" placeholder="e.g., 2000" value={quota.budget_monthly_usd} onChange={(e) => setQuota({ ...quota, budget_monthly_usd: e.target.value })} />
              </div>
            </div>
          </Section>

          {/* 3. Guardrails */}
          <Section title={t('routes.create.guardrails')} description={t('routes.create.guardrailsDesc')} icon={Shield}>
            <div className="space-y-4">
              <h4 className="text-sm font-medium text-gray-700 dark:text-gray-300">{t('routes.create.inputGuards')}</h4>
              <div className="rounded-lg border border-gray-200 p-3 dark:border-gray-700">
                <label className="flex items-center gap-2">
                  <input type="checkbox" checked={guardrails.input_pii_enabled} onChange={(e) => setGuardrails({ ...guardrails, input_pii_enabled: e.target.checked })} className="h-4 w-4 rounded border-gray-300 text-primary-600" />
                  <span className="font-medium">{t('routes.create.piiDetection')}</span>
                </label>
                {guardrails.input_pii_enabled && (
                  <div className="mt-3 space-y-3">
                    <select value={guardrails.input_pii_action} onChange={(e) => setGuardrails({ ...guardrails, input_pii_action: e.target.value as 'block' | 'mask' | 'log_only' })} className="input text-sm">
                      <option value="mask">{t('routes.create.actionMask')}</option>
                      <option value="block">{t('routes.create.actionBlockShort')}</option>
                      <option value="log_only">{t('routes.create.actionLogOnly')}</option>
                    </select>
                    <div className="flex flex-wrap gap-2">
                      {PII_TYPES.map((type) => (
                        <label key={type} className={`cursor-pointer rounded border px-2 py-1 text-xs ${guardrails.input_pii_types.includes(type) ? 'border-primary-500 bg-primary-50 text-primary-700' : 'border-gray-200 text-gray-600'}`}>
                          <input type="checkbox" checked={guardrails.input_pii_types.includes(type)} onChange={(e) => e.target.checked ? setGuardrails({ ...guardrails, input_pii_types: [...guardrails.input_pii_types, type] }) : setGuardrails({ ...guardrails, input_pii_types: guardrails.input_pii_types.filter((t) => t !== type) })} className="sr-only" />
                          {type}
                        </label>
                      ))}
                    </div>
                  </div>
                )}
              </div>
              <div className="rounded-lg border border-gray-200 p-3 dark:border-gray-700">
                <label className="flex items-center gap-2">
                  <input type="checkbox" checked={guardrails.input_injection_enabled} onChange={(e) => setGuardrails({ ...guardrails, input_injection_enabled: e.target.checked })} className="h-4 w-4 rounded border-gray-300 text-primary-600" />
                  <span className="font-medium">{t('routes.create.injectionDetection')}</span>
                </label>
              </div>
            </div>
          </Section>

          {/* 4. Prompt Engineering */}
          <Section title={t('routes.create.promptEngineering')} description={t('routes.create.promptEngineeringDesc')} icon={FileText}>
            <div className="space-y-4">
              <div>
                <label className="mb-1 block text-sm font-medium text-gray-700 dark:text-gray-300">{t('routes.create.systemPromptMode')}</label>
                <select value={prompt.system_prompt_mode} onChange={(e) => setPrompt({ ...prompt, system_prompt_mode: e.target.value as PromptConfig['system_prompt_mode'] })} className="input">
                  <option value="prepend">{t('routes.create.promptModePrepend')}</option>
                  <option value="replace">{t('routes.create.promptModeReplace')}</option>
                  <option value="merge">{t('routes.create.promptModeMerge')}</option>
                  <option value="user_only">{t('routes.create.promptModeUserOnly')}</option>
                </select>
              </div>
              <div>
                <label className="mb-1 block text-sm font-medium text-gray-700 dark:text-gray-300">{t('routes.create.systemPromptTemplate')}</label>
                <textarea
                  placeholder={t('routes.create.systemPromptPlaceholder')}
                  value={prompt.system_prompt_template}
                  onChange={(e) => setPrompt({ ...prompt, system_prompt_template: e.target.value })}
                  className="input min-h-[120px] font-mono text-sm"
                />
              </div>
            </div>
          </Section>

          {/* 5. Transform */}
          <Section title={t('routes.create.transform')} description={t('routes.create.transformDesc')} icon={Repeat}>
            <div className="grid gap-4 sm:grid-cols-3">
              <Input label={t('routes.create.temperature')} type="number" step="0.1" min="0" max="2" placeholder="e.g., 0.7" value={transform.request_temperature} onChange={(e) => setTransform({ ...transform, request_temperature: e.target.value })} />
              <Input label={t('routes.create.maxTokens')} type="number" placeholder="e.g., 4096" value={transform.request_max_tokens} onChange={(e) => setTransform({ ...transform, request_max_tokens: e.target.value })} />
              <Input label={t('routes.create.topP')} type="number" step="0.1" min="0" max="1" placeholder="e.g., 0.9" value={transform.request_top_p} onChange={(e) => setTransform({ ...transform, request_top_p: e.target.value })} />
            </div>
          </Section>

          {/* 6. Cache */}
          <Section title={t('routes.create.cache')} description={t('routes.create.cacheDesc')} icon={Database}>
            <div className="space-y-4">
              <label className="flex items-center gap-2">
                <input type="checkbox" checked={cache.exact_enabled} onChange={(e) => setCache({ ...cache, exact_enabled: e.target.checked })} className="h-4 w-4 rounded border-gray-300 text-primary-600" />
                <span className="font-medium">{t('routes.create.exactMatchCache')}</span>
              </label>
              {cache.exact_enabled && (
                <Input label={t('routes.create.ttlSeconds')} type="number" value={cache.exact_ttl_secs} onChange={(e) => setCache({ ...cache, exact_ttl_secs: e.target.value })} />
              )}
              <label className="flex items-center gap-2">
                <input type="checkbox" checked={cache.semantic_enabled} onChange={(e) => setCache({ ...cache, semantic_enabled: e.target.checked })} className="h-4 w-4 rounded border-gray-300 text-primary-600" />
                <span className="font-medium">{t('routes.create.semanticCache')}</span>
              </label>
            </div>
          </Section>

          {/* 7. Logging */}
          <Section title={t('routes.create.loggingAudit')} description={t('routes.create.loggingAuditDesc')} icon={ScrollText}>
            <div className="space-y-4">
              <label className="flex items-center gap-2">
                <input type="checkbox" checked={logging.enabled} onChange={(e) => setLogging({ ...logging, enabled: e.target.checked })} className="h-4 w-4 rounded border-gray-300 text-primary-600" />
                <span className="font-medium">{t('routes.create.enableLogging')}</span>
              </label>
              {logging.enabled && (
                <div>
                  <label className="mb-1 block text-sm font-medium text-gray-700 dark:text-gray-300">{t('routes.create.logLevel')}</label>
                  <select value={logging.level} onChange={(e) => setLogging({ ...logging, level: e.target.value as 'full' | 'minimal' | 'none' })} className="input">
                    <option value="full">{t('routes.create.logLevelFull')}</option>
                    <option value="minimal">{t('routes.create.logLevelMinimal')}</option>
                    <option value="none">{t('routes.create.logLevelNone')}</option>
                  </select>
                </div>
              )}
            </div>
          </Section>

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
