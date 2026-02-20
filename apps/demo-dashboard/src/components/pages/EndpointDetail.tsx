import React, { useState, useMemo, useCallback } from 'react'
import { motion, AnimatePresence } from 'framer-motion'
import {
  ArrowLeft,
  Activity,
  Clock,
  Zap,
  DollarSign,
  AlertTriangle,
  CheckCircle,
  XCircle,
  ChevronDown,
  ChevronRight,
  ChevronUp,
  Search,
  Filter,
  Download,
  Key,
  User,
  Server,
  Shield,
  Code,
  MessageSquare,
  Settings,
  Eye,
  Copy,
  RefreshCw,
  RotateCcw,
  Scale,
  Shuffle,
  Brain,
  Sparkles,
  Plus,
  Trash2,
  Check,
  Gauge,
  Wallet,
  TrendingUp,
  Lock,
  AlertCircle,
  EyeOff,
  FileText,
  Database,
  Target,
  Settings2,
  Workflow,
  type LucideIcon,
} from 'lucide-react'
import { Card, CardHeader, CardTitle, CardContent, StatCard } from '@/components/ui/Card'
import { Button } from '@/components/ui/Button'
import { Badge } from '@/components/ui/Badge'
import { Input as UIInput } from '@/components/ui/Input'
import { Tabs } from '@/components/ui/Tabs'
import { Table, TableHeader, TableBody, TableRow, TableHead, TableCell } from '@/components/ui/Table'
import { PageHeader } from '@/components/layout/PageHeader'
import { formatNumber, formatCurrency, cn } from '@/lib/utils'
import { endpoints, traces, endpointGuardrails, guardrailRules } from '@/lib/mockData'
import { useTheme } from '@/contexts/ThemeContext'

interface EndpointDetailProps {
  endpointId: string
  onBack: () => void
}

// ============ Route 配置类型 ============

interface TargetConfig {
  id: string
  provider: string
  model: string
  weight?: number
  priority?: number
}

interface SemanticIntent {
  id: string
  pattern: string
  target: { provider: string; model: string }
}

interface RouteConfig {
  name: string
  description: string
  enabled: boolean
  routing: {
    strategy: 'fallback' | 'weighted' | 'round_robin' | 'semantic' | 'smart'
    targets: TargetConfig[]
    semantic: { intents: SemanticIntent[] }
    smart: { optimize_for: 'cost' | 'latency' | 'quality' | 'balanced' }
    retry: { max_retries: number; delay_ms: number; backoff: 'fixed' | 'exponential' }
    timeout_secs: number
  }
  quota: {
    rpm: number
    tpm: number
    rpd: number
    tpd: number
    budget: { daily_usd: number; monthly_usd: number; alert_threshold: number; action: 'alert' | 'block' }
    concurrency: { max_concurrent: number; queue_timeout_ms: number }
  }
  guardrails: {
    input: {
      pii: { enabled: boolean; action: 'block' | 'mask' | 'log_only' }
      injection: { enabled: boolean; action: 'block' }
      sensitive_words: { enabled: boolean; action: 'block' | 'mask'; custom_words: string[] }
      moderation: { enabled: boolean; provider: 'platform' | 'openai' | 'azure'; action: 'block' | 'flag' }
    }
    output: {
      pii: { enabled: boolean; action: 'mask' }
      content_filter: { enabled: boolean; block_categories: string[] }
    }
  }
  prompt: {
    system_prompt: {
      mode: 'prepend' | 'replace' | 'merge' | 'user_only'
      template: string
      allow_user_override: boolean
      blocked_instructions: string[]
    }
  }
  transform: {
    request: {
      params: { temperature: number; max_tokens: number; top_p: number }
      messages: { max_messages: number; max_content_length: number; truncate_strategy: 'tail' | 'head' | 'middle' }
    }
    response: { normalize: boolean }
  }
  cache: {
    enabled: boolean
    exact: { enabled: boolean; ttl_secs: number }
    semantic: { enabled: boolean; similarity_threshold: number; ttl_secs: number }
  }
  logging: {
    enabled: boolean
    level: 'full' | 'minimal' | 'none'
    record: { request_body: boolean; response_body: boolean; latency: boolean; tokens: boolean; cost: boolean }
    redact: { enabled: boolean; pii: boolean }
  }
}

// ============ 数据常量 ============

const PROVIDERS = {
  openai: {
    name: 'OpenAI',
    color: '#10a37f',
    icon: '🤖',
    models: [
      { id: 'gpt-4o', name: 'GPT-4o', context: '128K', cost: 0.005 },
      { id: 'gpt-4o-mini', name: 'GPT-4o Mini', context: '128K', cost: 0.00015 },
      { id: 'gpt-4-turbo', name: 'GPT-4 Turbo', context: '128K', cost: 0.01 },
      { id: 'gpt-3.5-turbo', name: 'GPT-3.5 Turbo', context: '16K', cost: 0.0005 },
    ],
  },
  anthropic: {
    name: 'Anthropic',
    color: '#d97757',
    icon: '🧠',
    models: [
      { id: 'claude-3-5-sonnet', name: 'Claude 3.5 Sonnet', context: '200K', cost: 0.003 },
      { id: 'claude-3-opus', name: 'Claude 3 Opus', context: '200K', cost: 0.015 },
      { id: 'claude-3-haiku', name: 'Claude 3 Haiku', context: '200K', cost: 0.00025 },
    ],
  },
  deepseek: {
    name: 'DeepSeek',
    color: '#3b82f6',
    icon: '🔮',
    models: [
      { id: 'deepseek-chat', name: 'DeepSeek V3', context: '64K', cost: 0.0002 },
      { id: 'deepseek-coder', name: 'DeepSeek Coder', context: '64K', cost: 0.0002 },
    ],
  },
  azure: {
    name: 'Azure OpenAI',
    color: '#0078d4',
    icon: '☁️',
    models: [
      { id: 'gpt-4-azure', name: 'GPT-4 (Azure)', context: '128K', cost: 0.012 },
      { id: 'gpt-35-azure', name: 'GPT-3.5 (Azure)', context: '16K', cost: 0.0006 },
    ],
  },
} as const

const ROUTING_STRATEGIES = [
  { id: 'fallback', label: '故障回退', desc: '按优先级依次尝试', icon: RotateCcw, color: '#f59e0b' },
  { id: 'weighted', label: '加权分流', desc: '按权重分配请求', icon: Scale, color: '#3b82f6' },
  { id: 'round_robin', label: '轮询', desc: '均匀分配请求', icon: Shuffle, color: '#22c55e' },
  { id: 'semantic', label: '语义路由', desc: '按意图匹配模型', icon: Brain, color: '#8b5cf6' },
  { id: 'smart', label: '智能路由', desc: '自动优化选择', icon: Sparkles, color: '#ec4899' },
] as const

const CONFIG_SECTIONS = [
  { id: 'routing', label: '路由策略', icon: Workflow },
  { id: 'quota', label: '限流预算', icon: Gauge },
  { id: 'guardrails', label: '安全护栏', icon: Shield },
  { id: 'prompt', label: 'Prompt', icon: MessageSquare },
  { id: 'transform', label: '格式转换', icon: Zap },
  { id: 'cache', label: '缓存', icon: Database },
  { id: 'logging', label: '日志审计', icon: FileText },
] as const

// ============ 默认配置 ============

const createDefaultConfig = (endpoint: typeof endpoints[0]): RouteConfig => ({
  name: endpoint.name,
  description: '',
  enabled: endpoint.status === 'active',
  routing: {
    strategy: 'fallback',
    targets: [{ id: '1', provider: 'openai', model: endpoint.model, priority: 1 }],
    semantic: { intents: [] },
    smart: { optimize_for: 'balanced' },
    retry: { max_retries: 3, delay_ms: 1000, backoff: 'exponential' },
    timeout_secs: 60,
  },
  quota: {
    rpm: endpoint.rpm,
    tpm: endpoint.tpm,
    rpd: 10000,
    tpd: 10000000,
    budget: { daily_usd: 100, monthly_usd: 2000, alert_threshold: 0.8, action: 'alert' },
    concurrency: { max_concurrent: 50, queue_timeout_ms: 5000 },
  },
  guardrails: {
    input: {
      pii: { enabled: endpoint.pii !== 'allow', action: endpoint.pii === 'block' ? 'block' : 'mask' },
      injection: { enabled: true, action: 'block' },
      sensitive_words: { enabled: false, action: 'block', custom_words: [] },
      moderation: { enabled: false, provider: 'platform', action: 'block' },
    },
    output: {
      pii: { enabled: true, action: 'mask' },
      content_filter: { enabled: false, block_categories: [] },
    },
  },
  prompt: {
    system_prompt: { mode: 'prepend', template: '', allow_user_override: true, blocked_instructions: [] },
  },
  transform: {
    request: {
      params: { temperature: 0.7, max_tokens: 4096, top_p: 1 },
      messages: { max_messages: 20, max_content_length: 10000, truncate_strategy: 'tail' },
    },
    response: { normalize: true },
  },
  cache: {
    enabled: false,
    exact: { enabled: true, ttl_secs: 3600 },
    semantic: { enabled: false, similarity_threshold: 0.92, ttl_secs: 86400 },
  },
  logging: {
    enabled: true,
    level: 'full',
    record: { request_body: true, response_body: true, latency: true, tokens: true, cost: true },
    redact: { enabled: true, pii: true },
  },
})

// ============ YAML 生成 ============

function configToYaml(config: RouteConfig): string {
  const lines: string[] = []
  lines.push('routes:')
  lines.push(`  ${config.name || 'untitled'}:`)
  if (config.description) lines.push(`    description: "${config.description}"`)
  lines.push(`    enabled: ${config.enabled}`)
  lines.push('')
  lines.push('    routing:')
  lines.push(`      strategy: ${config.routing.strategy}`)
  if (config.routing.targets.length > 0) {
    lines.push('      targets:')
    config.routing.targets.forEach((t) => {
      lines.push(`        - provider: ${t.provider}`)
      lines.push(`          model: ${t.model}`)
      if (config.routing.strategy === 'weighted' && t.weight) lines.push(`          weight: ${t.weight}`)
      if (config.routing.strategy === 'fallback' && t.priority) lines.push(`          priority: ${t.priority}`)
    })
  }
  if (config.routing.strategy === 'semantic' && config.routing.semantic.intents.length > 0) {
    lines.push('      semantic:')
    lines.push('        intents:')
    config.routing.semantic.intents.forEach((i) => {
      lines.push(`          - pattern: "${i.pattern}"`)
      lines.push(`            target: { provider: ${i.target.provider}, model: ${i.target.model} }`)
    })
  }
  if (config.routing.strategy === 'smart') {
    lines.push('      smart:')
    lines.push(`        optimize_for: ${config.routing.smart.optimize_for}`)
  }
  lines.push(`      retry: { max_retries: ${config.routing.retry.max_retries}, delay_ms: ${config.routing.retry.delay_ms}, backoff: ${config.routing.retry.backoff} }`)
  lines.push(`      timeout_secs: ${config.routing.timeout_secs}`)
  lines.push('')
  lines.push('    quota:')
  lines.push(`      rpm: ${config.quota.rpm}`)
  lines.push(`      tpm: ${config.quota.tpm}`)
  lines.push('      budget:')
  lines.push(`        daily_usd: ${config.quota.budget.daily_usd}`)
  lines.push(`        monthly_usd: ${config.quota.budget.monthly_usd}`)
  lines.push(`        action: ${config.quota.budget.action}`)
  lines.push('')
  lines.push('    guardrails:')
  lines.push('      input:')
  lines.push(`        pii: { enabled: ${config.guardrails.input.pii.enabled}, action: ${config.guardrails.input.pii.action} }`)
  lines.push(`        injection: { enabled: ${config.guardrails.input.injection.enabled}, action: ${config.guardrails.input.injection.action} }`)
  lines.push('      output:')
  lines.push(`        pii: { enabled: ${config.guardrails.output.pii.enabled}, action: ${config.guardrails.output.pii.action} }`)
  lines.push('')
  if (config.prompt.system_prompt.template) {
    lines.push('    prompt:')
    lines.push('      system_prompt:')
    lines.push(`        mode: ${config.prompt.system_prompt.mode}`)
    lines.push(`        template: "${config.prompt.system_prompt.template.replace(/\n/g, '\\n')}"`)
    lines.push('')
  }
  lines.push('    transform:')
  lines.push('      request:')
  lines.push(`        params: { temperature: ${config.transform.request.params.temperature}, max_tokens: ${config.transform.request.params.max_tokens} }`)
  lines.push('')
  if (config.cache.enabled) {
    lines.push('    cache:')
    if (config.cache.exact.enabled) lines.push(`      exact: { enabled: true, ttl_secs: ${config.cache.exact.ttl_secs} }`)
    if (config.cache.semantic.enabled) lines.push(`      semantic: { enabled: true, similarity_threshold: ${config.cache.semantic.similarity_threshold} }`)
    lines.push('')
  }
  lines.push('    logging:')
  lines.push(`      level: ${config.logging.level}`)
  lines.push(`      record: { request_body: ${config.logging.record.request_body}, response_body: ${config.logging.record.response_body} }`)
  lines.push(`      redact: { pii: ${config.logging.redact.pii} }`)
  return lines.join('\n')
}

// ============ 配置子组件 ============

function Toggle({ checked, onChange, color }: { checked: boolean; onChange: (v: boolean) => void; color?: string }) {
  const { theme } = useTheme()
  return (
    <button
      onClick={() => onChange(!checked)}
      className={cn('w-10 h-5 rounded-full transition-colors relative flex-shrink-0')}
      style={{ backgroundColor: checked ? (color || '#8b5cf6') : theme.mode === 'light' ? '#d4d4d8' : '#52525b' }}
    >
      <div
        className={cn('absolute top-0.5 w-4 h-4 rounded-full bg-white shadow transition-all')}
        style={{ left: checked ? '22px' : '2px' }}
      />
    </button>
  )
}

function ConfigInput({
  value,
  onChange,
  type = 'text',
  placeholder,
  className,
  ...props
}: {
  value: string | number
  onChange: (v: string) => void
  type?: 'text' | 'number'
  placeholder?: string
  className?: string
  min?: number
  max?: number
  step?: number
}) {
  const { theme } = useTheme()
  return (
    <input
      type={type}
      value={value}
      onChange={(e) => onChange(e.target.value)}
      placeholder={placeholder}
      className={cn(
        'w-full px-3 py-2 rounded-lg border text-sm transition-colors',
        theme.mode === 'light' ? 'bg-white border-zinc-200 focus:border-violet-500' : 'bg-zinc-800 border-zinc-700 focus:border-violet-500',
        'focus:outline-none focus:ring-2 focus:ring-violet-500/20',
        className
      )}
      {...props}
    />
  )
}

function ConfigSelect({ value, onChange, options }: { value: string; onChange: (v: string) => void; options: { value: string; label: string }[] }) {
  const { theme } = useTheme()
  return (
    <select
      value={value}
      onChange={(e) => onChange(e.target.value)}
      className={cn(
        'w-full px-3 py-2 rounded-lg border text-sm transition-colors appearance-none cursor-pointer',
        theme.mode === 'light' ? 'bg-white border-zinc-200' : 'bg-zinc-800 border-zinc-700'
      )}
    >
      {options.map((o) => (
        <option key={o.value} value={o.value}>{o.label}</option>
      ))}
    </select>
  )
}

function ConfigRow({ label, description, children, horizontal = false }: { label: string; description?: string; children: React.ReactNode; horizontal?: boolean }) {
  const { theme } = useTheme()
  return (
    <div className={cn(horizontal ? 'flex items-center justify-between gap-4' : 'space-y-2')}>
      <div>
        <div className={cn('text-sm font-medium', theme.text_primary)}>{label}</div>
        {description && <div className={cn('text-xs mt-0.5', theme.text_tertiary)}>{description}</div>}
      </div>
      <div className={horizontal ? 'flex-shrink-0' : ''}>{children}</div>
    </div>
  )
}

function ConfigCard({ title, icon: Icon, children, defaultOpen = false, badge }: { title: string; icon: LucideIcon; children: React.ReactNode; defaultOpen?: boolean; badge?: string | number }) {
  const { theme } = useTheme()
  const [open, setOpen] = useState(defaultOpen)
  return (
    <div className={cn('rounded-xl border overflow-hidden transition-all', theme.mode === 'light' ? 'bg-white border-zinc-200' : 'bg-zinc-900 border-zinc-800')}>
      <button onClick={() => setOpen(!open)} className={cn('w-full flex items-center gap-3 px-4 py-3 transition-colors', theme.mode === 'light' ? 'hover:bg-zinc-50' : 'hover:bg-zinc-800')}>
        <Icon size={18} className={theme.text_secondary} />
        <span className={cn('flex-1 text-left font-medium', theme.text_primary)}>{title}</span>
        {badge !== undefined && <span className="px-2 py-0.5 rounded-full text-xs bg-violet-100 text-violet-700 dark:bg-violet-900/30 dark:text-violet-400">{badge}</span>}
        <ChevronRight size={16} className={cn('transition-transform', theme.text_tertiary, open && 'rotate-90')} />
      </button>
      <AnimatePresence>
        {open && (
          <motion.div initial={{ height: 0 }} animate={{ height: 'auto' }} exit={{ height: 0 }} className="overflow-hidden">
            <div className={cn('px-4 pb-4 pt-2 border-t', theme.border_base)}>{children}</div>
          </motion.div>
        )}
      </AnimatePresence>
    </div>
  )
}

function ModelSelector({ targets, onChange, strategy }: { targets: TargetConfig[]; onChange: (targets: TargetConfig[]) => void; strategy: RouteConfig['routing']['strategy'] }) {
  const { theme } = useTheme()
  const [showAdd, setShowAdd] = useState(false)

  const addTarget = (provider: string, model: string) => {
    const newTarget: TargetConfig = { id: `${provider}-${model}-${Date.now()}`, provider, model, weight: 1, priority: targets.length + 1 }
    onChange([...targets, newTarget])
    setShowAdd(false)
  }

  const removeTarget = (id: string) => onChange(targets.filter((t) => t.id !== id))
  const updateTarget = (id: string, updates: Partial<TargetConfig>) => onChange(targets.map((t) => (t.id === id ? { ...t, ...updates } : t)))
  const totalWeight = targets.reduce((sum, t) => sum + (t.weight || 1), 0)

  return (
    <div className="space-y-3">
      {targets.map((target, index) => {
        const provider = PROVIDERS[target.provider as keyof typeof PROVIDERS]
        const model = provider?.models.find((m) => m.id === target.model)
        const percentage = strategy === 'weighted' ? Math.round(((target.weight || 1) / totalWeight) * 100) : null

        return (
          <div key={target.id} className={cn('flex items-center gap-3 p-3 rounded-xl border', theme.mode === 'light' ? 'bg-white border-zinc-200' : 'bg-zinc-800 border-zinc-700')}>
            {strategy === 'fallback' && (
              <div className={cn('w-6 h-6 rounded-full flex items-center justify-center text-xs font-bold', index === 0 ? 'bg-emerald-100 text-emerald-700' : 'bg-zinc-100 text-zinc-600 dark:bg-zinc-700 dark:text-zinc-300')}>
                {index + 1}
              </div>
            )}
            <div className="w-8 h-8 rounded-lg flex items-center justify-center text-sm" style={{ backgroundColor: `${provider?.color}20` }}>
              {provider?.icon}
            </div>
            <div className="flex-1 min-w-0">
              <div className={cn('text-sm font-medium', theme.text_primary)}>{model?.name || target.model}</div>
              <div className={cn('text-xs', theme.text_tertiary)}>{provider?.name}</div>
            </div>
            {strategy === 'weighted' && (
              <div className="flex items-center gap-2">
                <input
                  type="number"
                  min={1}
                  max={100}
                  value={target.weight || 1}
                  onChange={(e) => updateTarget(target.id, { weight: parseInt(e.target.value) || 1 })}
                  className={cn('w-16 px-2 py-1 text-sm rounded border text-center', theme.mode === 'light' ? 'border-zinc-200' : 'border-zinc-600')}
                />
                <span className={cn('text-xs w-10', theme.text_tertiary)}>{percentage}%</span>
              </div>
            )}
            <button onClick={() => removeTarget(target.id)} className={cn('p-1.5 rounded-lg transition-colors', 'hover:bg-red-100 hover:text-red-600 dark:hover:bg-red-900/30', theme.text_tertiary)}>
              <Trash2 size={14} />
            </button>
          </div>
        )
      })}

      <div className="relative">
        <button
          onClick={() => setShowAdd(!showAdd)}
          className={cn('w-full flex items-center justify-center gap-2 p-3 rounded-xl border-2 border-dashed transition-all', theme.mode === 'light' ? 'border-zinc-300 hover:border-violet-400 hover:bg-violet-50' : 'border-zinc-600 hover:border-violet-500 hover:bg-violet-900/20')}
        >
          <Plus size={16} className={theme.text_tertiary} />
          <span className={cn('text-sm', theme.text_secondary)}>添加模型</span>
        </button>
        <AnimatePresence>
          {showAdd && (
            <motion.div initial={{ opacity: 0, y: 10 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0, y: 10 }} className={cn('absolute top-full left-0 right-0 mt-2 z-50 rounded-xl border shadow-xl overflow-hidden', theme.mode === 'light' ? 'bg-white border-zinc-200' : 'bg-zinc-800 border-zinc-700')}>
              <div className="max-h-[300px] overflow-y-auto p-2">
                {Object.entries(PROVIDERS).map(([providerKey, provider]) => (
                  <div key={providerKey} className="mb-2">
                    <div className={cn('px-2 py-1 text-xs font-medium flex items-center gap-1.5', theme.text_tertiary)}>
                      <span>{provider.icon}</span>
                      {provider.name}
                    </div>
                    <div className="space-y-1">
                      {provider.models.map((model) => {
                        const exists = targets.some((t) => t.provider === providerKey && t.model === model.id)
                        return (
                          <button
                            key={model.id}
                            disabled={exists}
                            onClick={() => addTarget(providerKey, model.id)}
                            className={cn('w-full flex items-center justify-between px-3 py-2 rounded-lg text-left transition-all', exists ? 'opacity-40 cursor-not-allowed' : theme.mode === 'light' ? 'hover:bg-zinc-50' : 'hover:bg-zinc-700')}
                          >
                            <span className={cn('text-sm', theme.text_primary)}>{model.name}</span>
                            <span className={cn('text-xs', theme.text_tertiary)}>${model.cost}/1K</span>
                          </button>
                        )
                      })}
                    </div>
                  </div>
                ))}
              </div>
            </motion.div>
          )}
        </AnimatePresence>
      </div>
    </div>
  )
}

function SemanticIntentEditor({ intents, onChange }: { intents: SemanticIntent[]; onChange: (intents: SemanticIntent[]) => void }) {
  const { theme } = useTheme()
  const addIntent = () => onChange([...intents, { id: `intent-${Date.now()}`, pattern: '', target: { provider: 'openai', model: 'gpt-4o' } }])
  const updateIntent = (id: string, updates: Partial<SemanticIntent>) => onChange(intents.map((i) => (i.id === id ? { ...i, ...updates } : i)))
  const removeIntent = (id: string) => onChange(intents.filter((i) => i.id !== id))

  return (
    <div className="space-y-3">
      {intents.map((intent) => (
        <div key={intent.id} className={cn('p-3 rounded-xl border space-y-3', theme.mode === 'light' ? 'bg-white border-zinc-200' : 'bg-zinc-800 border-zinc-700')}>
          <div className="flex items-center gap-2">
            <ConfigInput value={intent.pattern} onChange={(v) => updateIntent(intent.id, { pattern: v })} placeholder="匹配模式 (正则)，如: 代码|编程|debug" className="flex-1" />
            <button onClick={() => removeIntent(intent.id)} className={cn('p-2 rounded-lg transition-colors', 'hover:bg-red-100 hover:text-red-600', theme.text_tertiary)}>
              <Trash2 size={14} />
            </button>
          </div>
          <div className="flex items-center gap-2">
            <Target size={14} className={theme.text_tertiary} />
            <span className={cn('text-xs', theme.text_tertiary)}>路由到:</span>
            <select
              value={`${intent.target.provider}:${intent.target.model}`}
              onChange={(e) => {
                const [provider, model] = e.target.value.split(':')
                updateIntent(intent.id, { target: { provider, model } })
              }}
              className={cn('flex-1 px-2 py-1 rounded border text-sm', theme.mode === 'light' ? 'bg-white border-zinc-200' : 'bg-zinc-700 border-zinc-600')}
            >
              {Object.entries(PROVIDERS).map(([pk, pv]) =>
                pv.models.map((m) => (
                  <option key={`${pk}:${m.id}`} value={`${pk}:${m.id}`}>
                    {pv.icon} {m.name}
                  </option>
                ))
              )}
            </select>
          </div>
        </div>
      ))}
      <button onClick={addIntent} className={cn('w-full flex items-center justify-center gap-2 p-3 rounded-xl border-2 border-dashed transition-all', theme.mode === 'light' ? 'border-zinc-300 hover:border-violet-400 hover:bg-violet-50' : 'border-zinc-600 hover:border-violet-500 hover:bg-violet-900/20')}>
        <Plus size={16} className={theme.text_tertiary} />
        <span className={cn('text-sm', theme.text_secondary)}>添加意图规则</span>
      </button>
    </div>
  )
}

// ============ Route 配置面板 ============

function RouteConfigPanel({ endpoint }: { endpoint: typeof endpoints[0] }) {
  const { theme } = useTheme()
  const [config, setConfig] = useState<RouteConfig>(() => createDefaultConfig(endpoint))
  const [activeSection, setActiveSection] = useState('routing')
  const [codeExpanded, setCodeExpanded] = useState(false)
  const [copied, setCopied] = useState(false)
  const [hasChanges, setHasChanges] = useState(false)

  const updateRouting = useCallback(<K extends keyof RouteConfig['routing']>(key: K, value: RouteConfig['routing'][K]) => {
    setConfig((prev) => ({ ...prev, routing: { ...prev.routing, [key]: value } }))
    setHasChanges(true)
  }, [])

  const updateQuota = useCallback(<K extends keyof RouteConfig['quota']>(key: K, value: RouteConfig['quota'][K]) => {
    setConfig((prev) => ({ ...prev, quota: { ...prev.quota, [key]: value } }))
    setHasChanges(true)
  }, [])

  const handleCopy = useCallback(() => {
    navigator.clipboard.writeText(configToYaml(config))
    setCopied(true)
    setTimeout(() => setCopied(false), 2000)
  }, [config])

  const handleDownload = useCallback(() => {
    const blob = new Blob([configToYaml(config)], { type: 'text/yaml' })
    const url = URL.createObjectURL(blob)
    const a = document.createElement('a')
    a.href = url
    a.download = `${config.name || 'route'}.yaml`
    a.click()
    URL.revokeObjectURL(url)
  }, [config])

  const handleSave = () => {
    setHasChanges(false)
    // TODO: 保存到后端
  }

  return (
    <div className="flex flex-col h-[calc(100vh-350px)] min-h-[500px]">
      {/* 顶部操作栏 */}
      <div className="flex items-center justify-between mb-4">
        <div className="flex items-center gap-3">
          <Toggle checked={config.enabled} onChange={(v) => { setConfig((prev) => ({ ...prev, enabled: v })); setHasChanges(true) }} color="#22c55e" />
          <span className={cn('text-sm', theme.text_secondary)}>{config.enabled ? '已启用' : '已禁用'}</span>
          {hasChanges && <span className="text-xs text-amber-500 flex items-center gap-1"><AlertTriangle size={12} />有未保存的更改</span>}
        </div>
        <div className="flex items-center gap-2">
          <button onClick={handleCopy} className={cn('flex items-center gap-2 px-3 py-1.5 rounded-lg text-sm transition-all', theme.mode === 'light' ? 'hover:bg-zinc-100' : 'hover:bg-zinc-800')}>
            {copied ? <Check size={14} /> : <Copy size={14} />}
            {copied ? '已复制' : '复制 YAML'}
          </button>
          <button onClick={handleDownload} className={cn('flex items-center gap-2 px-3 py-1.5 rounded-lg text-sm transition-all', theme.mode === 'light' ? 'hover:bg-zinc-100' : 'hover:bg-zinc-800')}>
            <Download size={14} />
            下载
          </button>
          <button
            onClick={handleSave}
            disabled={!hasChanges}
            className={cn('flex items-center gap-2 px-4 py-1.5 rounded-lg text-sm font-medium text-white transition-all', hasChanges ? 'bg-gradient-to-r from-violet-600 to-indigo-600 hover:from-violet-700 hover:to-indigo-700' : 'bg-zinc-400 cursor-not-allowed')}
          >
            <Sparkles size={14} />
            保存配置
          </button>
        </div>
      </div>

      {/* 主体 */}
      <div className="flex-1 flex gap-4 min-h-0">
        {/* 左侧导航 */}
        <div className="w-40 flex-shrink-0 space-y-1">
          {CONFIG_SECTIONS.map((section) => {
            const Icon = section.icon
            const isActive = activeSection === section.id
            return (
              <button
                key={section.id}
                onClick={() => setActiveSection(section.id)}
                className={cn('w-full flex items-center gap-2 px-3 py-2 rounded-lg text-sm transition-all text-left', isActive ? 'bg-violet-100 text-violet-700 dark:bg-violet-900/30 dark:text-violet-400 font-medium' : cn(theme.text_secondary, theme.mode === 'light' ? 'hover:bg-zinc-100' : 'hover:bg-zinc-800'))}
              >
                <Icon size={15} />
                {section.label}
              </button>
            )
          })}
        </div>

        {/* 右侧内容 */}
        <div className={cn('flex-1 rounded-xl border overflow-hidden', theme.mode === 'light' ? 'bg-white border-zinc-200' : 'bg-zinc-900 border-zinc-800')}>
          <div className="h-full overflow-y-auto p-5">
            {/* 路由策略 */}
            {activeSection === 'routing' && (
              <div className="space-y-5">
                <div>
                  <div className={cn('text-sm font-medium mb-3', theme.text_primary)}>路由策略</div>
                  <div className="grid grid-cols-5 gap-2">
                    {ROUTING_STRATEGIES.map((strategy) => {
                      const Icon = strategy.icon
                      const isSelected = config.routing.strategy === strategy.id
                      return (
                        <button key={strategy.id} onClick={() => updateRouting('strategy', strategy.id as RouteConfig['routing']['strategy'])} className={cn('flex flex-col items-center gap-1.5 p-3 rounded-xl border-2 transition-all', isSelected ? 'border-current' : theme.mode === 'light' ? 'border-zinc-200 hover:border-zinc-300' : 'border-zinc-700 hover:border-zinc-600')} style={{ color: isSelected ? strategy.color : undefined, borderColor: isSelected ? strategy.color : undefined }}>
                          <Icon size={20} style={{ color: strategy.color }} />
                          <div className={cn('text-xs font-medium', isSelected ? '' : theme.text_primary)}>{strategy.label}</div>
                        </button>
                      )
                    })}
                  </div>
                </div>

                {config.routing.strategy !== 'semantic' && config.routing.strategy !== 'smart' && (
                  <div>
                    <div className={cn('text-sm font-medium mb-3', theme.text_primary)}>
                      目标模型
                      {config.routing.strategy === 'fallback' && <span className={cn('ml-2 text-xs font-normal', theme.text_tertiary)}>(按优先级排序)</span>}
                    </div>
                    <ModelSelector targets={config.routing.targets} onChange={(targets) => updateRouting('targets', targets)} strategy={config.routing.strategy} />
                  </div>
                )}

                {config.routing.strategy === 'semantic' && (
                  <div>
                    <div className={cn('text-sm font-medium mb-3', theme.text_primary)}>意图规则</div>
                    <SemanticIntentEditor intents={config.routing.semantic.intents} onChange={(intents) => updateRouting('semantic', { intents })} />
                  </div>
                )}

                {config.routing.strategy === 'smart' && (
                  <div>
                    <div className={cn('text-sm font-medium mb-3', theme.text_primary)}>优化目标</div>
                    <div className="grid grid-cols-4 gap-2">
                      {[
                        { id: 'cost', label: '成本优先', icon: DollarSign },
                        { id: 'latency', label: '速度优先', icon: Zap },
                        { id: 'quality', label: '质量优先', icon: Sparkles },
                        { id: 'balanced', label: '均衡', icon: Scale },
                      ].map((opt) => {
                        const Icon = opt.icon
                        const isSelected = config.routing.smart.optimize_for === opt.id
                        return (
                          <button key={opt.id} onClick={() => updateRouting('smart', { optimize_for: opt.id as RouteConfig['routing']['smart']['optimize_for'] })} className={cn('flex flex-col items-center gap-1.5 p-3 rounded-xl border-2 transition-all', isSelected ? 'border-violet-500 bg-violet-50 dark:bg-violet-900/20' : theme.mode === 'light' ? 'border-zinc-200 hover:border-zinc-300' : 'border-zinc-700 hover:border-zinc-600')}>
                            <Icon size={18} className={isSelected ? 'text-violet-600' : theme.text_tertiary} />
                            <div className={cn('text-xs font-medium', theme.text_primary)}>{opt.label}</div>
                          </button>
                        )
                      })}
                    </div>
                  </div>
                )}

                <div className="grid grid-cols-3 gap-4">
                  <ConfigRow label="最大重试">
                    <ConfigInput type="number" min={0} max={10} value={config.routing.retry.max_retries} onChange={(v) => updateRouting('retry', { ...config.routing.retry, max_retries: parseInt(v) || 0 })} />
                  </ConfigRow>
                  <ConfigRow label="重试延迟 (ms)">
                    <ConfigInput type="number" min={0} value={config.routing.retry.delay_ms} onChange={(v) => updateRouting('retry', { ...config.routing.retry, delay_ms: parseInt(v) || 1000 })} />
                  </ConfigRow>
                  <ConfigRow label="超时 (秒)">
                    <ConfigInput type="number" min={1} max={300} value={config.routing.timeout_secs} onChange={(v) => updateRouting('timeout_secs', parseInt(v) || 60)} />
                  </ConfigRow>
                </div>
              </div>
            )}

            {/* 限流预算 */}
            {activeSection === 'quota' && (
              <div className="space-y-5">
                <ConfigCard title="速率限制" icon={Gauge} defaultOpen>
                  <div className="grid grid-cols-2 gap-4">
                    <ConfigRow label="RPM" description="每分钟请求数">
                      <ConfigInput type="number" value={config.quota.rpm} onChange={(v) => updateQuota('rpm', parseInt(v) || 100)} />
                    </ConfigRow>
                    <ConfigRow label="TPM" description="每分钟 Token 数">
                      <ConfigInput type="number" value={config.quota.tpm} onChange={(v) => updateQuota('tpm', parseInt(v) || 100000)} />
                    </ConfigRow>
                    <ConfigRow label="RPD" description="每日请求数">
                      <ConfigInput type="number" value={config.quota.rpd} onChange={(v) => updateQuota('rpd', parseInt(v) || 10000)} />
                    </ConfigRow>
                    <ConfigRow label="TPD" description="每日 Token 数">
                      <ConfigInput type="number" value={config.quota.tpd} onChange={(v) => updateQuota('tpd', parseInt(v) || 10000000)} />
                    </ConfigRow>
                  </div>
                </ConfigCard>
                <ConfigCard title="预算限额" icon={Wallet} defaultOpen>
                  <div className="grid grid-cols-2 gap-4">
                    <ConfigRow label="每日限额 (USD)">
                      <ConfigInput type="number" step={0.01} value={config.quota.budget.daily_usd} onChange={(v) => updateQuota('budget', { ...config.quota.budget, daily_usd: parseFloat(v) || 100 })} />
                    </ConfigRow>
                    <ConfigRow label="每月限额 (USD)">
                      <ConfigInput type="number" step={0.01} value={config.quota.budget.monthly_usd} onChange={(v) => updateQuota('budget', { ...config.quota.budget, monthly_usd: parseFloat(v) || 2000 })} />
                    </ConfigRow>
                    <ConfigRow label="告警阈值">
                      <ConfigInput type="number" min={0} max={1} step={0.1} value={config.quota.budget.alert_threshold} onChange={(v) => updateQuota('budget', { ...config.quota.budget, alert_threshold: parseFloat(v) || 0.8 })} />
                    </ConfigRow>
                    <ConfigRow label="达到限额时">
                      <ConfigSelect value={config.quota.budget.action} onChange={(v) => updateQuota('budget', { ...config.quota.budget, action: v as 'alert' | 'block' })} options={[{ value: 'alert', label: '仅告警' }, { value: 'block', label: '阻断请求' }]} />
                    </ConfigRow>
                  </div>
                </ConfigCard>
                <ConfigCard title="并发控制" icon={TrendingUp}>
                  <div className="grid grid-cols-2 gap-4">
                    <ConfigRow label="最大并发数">
                      <ConfigInput type="number" value={config.quota.concurrency.max_concurrent} onChange={(v) => updateQuota('concurrency', { ...config.quota.concurrency, max_concurrent: parseInt(v) || 50 })} />
                    </ConfigRow>
                    <ConfigRow label="排队超时 (ms)">
                      <ConfigInput type="number" value={config.quota.concurrency.queue_timeout_ms} onChange={(v) => updateQuota('concurrency', { ...config.quota.concurrency, queue_timeout_ms: parseInt(v) || 5000 })} />
                    </ConfigRow>
                  </div>
                </ConfigCard>
              </div>
            )}

            {/* Guardrails */}
            {activeSection === 'guardrails' && (
              <div className="space-y-5">
                <ConfigCard title="输入检查" icon={Shield} defaultOpen badge={Object.values(config.guardrails.input).filter((v) => v.enabled).length}>
                  <div className="space-y-3">
                    <div className="flex items-center justify-between p-3 rounded-lg bg-zinc-50 dark:bg-zinc-800">
                      <div className="flex items-center gap-3">
                        <Lock size={16} className="text-violet-500" />
                        <div>
                          <div className={cn('text-sm font-medium', theme.text_primary)}>PII 检测</div>
                          <div className={cn('text-xs', theme.text_tertiary)}>检测并处理隐私信息</div>
                        </div>
                      </div>
                      <div className="flex items-center gap-3">
                        <ConfigSelect value={config.guardrails.input.pii.action} onChange={(v) => setConfig((prev) => ({ ...prev, guardrails: { ...prev.guardrails, input: { ...prev.guardrails.input, pii: { ...prev.guardrails.input.pii, action: v as 'block' | 'mask' | 'log_only' } } } }))} options={[{ value: 'block', label: '阻断' }, { value: 'mask', label: '脱敏' }, { value: 'log_only', label: '仅记录' }]} />
                        <Toggle checked={config.guardrails.input.pii.enabled} onChange={(v) => { setConfig((prev) => ({ ...prev, guardrails: { ...prev.guardrails, input: { ...prev.guardrails.input, pii: { ...prev.guardrails.input.pii, enabled: v } } } })); setHasChanges(true) }} />
                      </div>
                    </div>
                    <div className="flex items-center justify-between p-3 rounded-lg bg-zinc-50 dark:bg-zinc-800">
                      <div className="flex items-center gap-3">
                        <AlertCircle size={16} className="text-red-500" />
                        <div>
                          <div className={cn('text-sm font-medium', theme.text_primary)}>注入攻击检测</div>
                          <div className={cn('text-xs', theme.text_tertiary)}>防止 Prompt Injection</div>
                        </div>
                      </div>
                      <Toggle checked={config.guardrails.input.injection.enabled} onChange={(v) => { setConfig((prev) => ({ ...prev, guardrails: { ...prev.guardrails, input: { ...prev.guardrails.input, injection: { ...prev.guardrails.input.injection, enabled: v } } } })); setHasChanges(true) }} color="#ef4444" />
                    </div>
                    <div className="flex items-center justify-between p-3 rounded-lg bg-zinc-50 dark:bg-zinc-800">
                      <div className="flex items-center gap-3">
                        <EyeOff size={16} className="text-amber-500" />
                        <div>
                          <div className={cn('text-sm font-medium', theme.text_primary)}>敏感词过滤</div>
                          <div className={cn('text-xs', theme.text_tertiary)}>自定义敏感词库</div>
                        </div>
                      </div>
                      <Toggle checked={config.guardrails.input.sensitive_words.enabled} onChange={(v) => { setConfig((prev) => ({ ...prev, guardrails: { ...prev.guardrails, input: { ...prev.guardrails.input, sensitive_words: { ...prev.guardrails.input.sensitive_words, enabled: v } } } })); setHasChanges(true) }} color="#f59e0b" />
                    </div>
                  </div>
                </ConfigCard>
                <ConfigCard title="输出检查" icon={Eye} badge={Object.values(config.guardrails.output).filter((v) => v.enabled).length}>
                  <div className="space-y-3">
                    <div className="flex items-center justify-between p-3 rounded-lg bg-zinc-50 dark:bg-zinc-800">
                      <div className="flex items-center gap-3">
                        <Lock size={16} className="text-violet-500" />
                        <div>
                          <div className={cn('text-sm font-medium', theme.text_primary)}>输出 PII 脱敏</div>
                          <div className={cn('text-xs', theme.text_tertiary)}>自动脱敏响应中的隐私信息</div>
                        </div>
                      </div>
                      <Toggle checked={config.guardrails.output.pii.enabled} onChange={(v) => { setConfig((prev) => ({ ...prev, guardrails: { ...prev.guardrails, output: { ...prev.guardrails.output, pii: { ...prev.guardrails.output.pii, enabled: v } } } })); setHasChanges(true) }} />
                    </div>
                    <div className="flex items-center justify-between p-3 rounded-lg bg-zinc-50 dark:bg-zinc-800">
                      <div className="flex items-center gap-3">
                        <Shield size={16} className="text-red-500" />
                        <div>
                          <div className={cn('text-sm font-medium', theme.text_primary)}>内容过滤</div>
                          <div className={cn('text-xs', theme.text_tertiary)}>过滤有害/不当内容</div>
                        </div>
                      </div>
                      <Toggle checked={config.guardrails.output.content_filter.enabled} onChange={(v) => { setConfig((prev) => ({ ...prev, guardrails: { ...prev.guardrails, output: { ...prev.guardrails.output, content_filter: { ...prev.guardrails.output.content_filter, enabled: v } } } })); setHasChanges(true) }} color="#ef4444" />
                    </div>
                  </div>
                </ConfigCard>
              </div>
            )}

            {/* Prompt */}
            {activeSection === 'prompt' && (
              <div className="space-y-5">
                <ConfigRow label="System Prompt 模式" description="如何处理用户传入的 system prompt">
                  <div className="grid grid-cols-4 gap-2 mt-2">
                    {[
                      { id: 'prepend', label: '追加', desc: '平台 + 用户' },
                      { id: 'replace', label: '替换', desc: '仅平台' },
                      { id: 'merge', label: '智能合并', desc: '自动合并' },
                      { id: 'user_only', label: '用户优先', desc: '仅用户' },
                    ].map((mode) => (
                      <button key={mode.id} onClick={() => { setConfig((prev) => ({ ...prev, prompt: { ...prev.prompt, system_prompt: { ...prev.prompt.system_prompt, mode: mode.id as RouteConfig['prompt']['system_prompt']['mode'] } } })); setHasChanges(true) }} className={cn('p-2.5 rounded-xl border-2 text-left transition-all', config.prompt.system_prompt.mode === mode.id ? 'border-violet-500 bg-violet-50 dark:bg-violet-900/20' : theme.mode === 'light' ? 'border-zinc-200 hover:border-zinc-300' : 'border-zinc-700 hover:border-zinc-600')}>
                        <div className={cn('text-sm font-medium', theme.text_primary)}>{mode.label}</div>
                        <div className={cn('text-[10px] mt-0.5', theme.text_tertiary)}>{mode.desc}</div>
                      </button>
                    ))}
                  </div>
                </ConfigRow>
                <ConfigRow label="平台 System Prompt">
                  <textarea value={config.prompt.system_prompt.template} onChange={(e) => { setConfig((prev) => ({ ...prev, prompt: { ...prev.prompt, system_prompt: { ...prev.prompt.system_prompt, template: e.target.value } } })); setHasChanges(true) }} placeholder="输入平台预设的 system prompt..." rows={5} className={cn('w-full px-3 py-2 rounded-lg border text-sm resize-none font-mono', theme.mode === 'light' ? 'bg-white border-zinc-200' : 'bg-zinc-800 border-zinc-700')} />
                </ConfigRow>
                <ConfigRow label="允许用户覆盖" description="是否允许用户传入自己的 system prompt" horizontal>
                  <Toggle checked={config.prompt.system_prompt.allow_user_override} onChange={(v) => { setConfig((prev) => ({ ...prev, prompt: { ...prev.prompt, system_prompt: { ...prev.prompt.system_prompt, allow_user_override: v } } })); setHasChanges(true) }} />
                </ConfigRow>
              </div>
            )}

            {/* Transform */}
            {activeSection === 'transform' && (
              <div className="space-y-5">
                <ConfigCard title="请求参数覆盖" icon={Settings2} defaultOpen>
                  <div className="grid grid-cols-3 gap-4">
                    <ConfigRow label="Temperature">
                      <ConfigInput type="number" min={0} max={2} step={0.1} value={config.transform.request.params.temperature} onChange={(v) => { setConfig((prev) => ({ ...prev, transform: { ...prev.transform, request: { ...prev.transform.request, params: { ...prev.transform.request.params, temperature: parseFloat(v) || 0.7 } } } })); setHasChanges(true) }} />
                    </ConfigRow>
                    <ConfigRow label="Max Tokens">
                      <ConfigInput type="number" min={1} value={config.transform.request.params.max_tokens} onChange={(v) => { setConfig((prev) => ({ ...prev, transform: { ...prev.transform, request: { ...prev.transform.request, params: { ...prev.transform.request.params, max_tokens: parseInt(v) || 4096 } } } })); setHasChanges(true) }} />
                    </ConfigRow>
                    <ConfigRow label="Top P">
                      <ConfigInput type="number" min={0} max={1} step={0.1} value={config.transform.request.params.top_p} onChange={(v) => { setConfig((prev) => ({ ...prev, transform: { ...prev.transform, request: { ...prev.transform.request, params: { ...prev.transform.request.params, top_p: parseFloat(v) || 1 } } } })); setHasChanges(true) }} />
                    </ConfigRow>
                  </div>
                </ConfigCard>
                <ConfigCard title="消息预处理" icon={MessageSquare}>
                  <div className="grid grid-cols-3 gap-4">
                    <ConfigRow label="最大消息数">
                      <ConfigInput type="number" min={1} value={config.transform.request.messages.max_messages} onChange={(v) => { setConfig((prev) => ({ ...prev, transform: { ...prev.transform, request: { ...prev.transform.request, messages: { ...prev.transform.request.messages, max_messages: parseInt(v) || 20 } } } })); setHasChanges(true) }} />
                    </ConfigRow>
                    <ConfigRow label="最大内容长度">
                      <ConfigInput type="number" min={1} value={config.transform.request.messages.max_content_length} onChange={(v) => { setConfig((prev) => ({ ...prev, transform: { ...prev.transform, request: { ...prev.transform.request, messages: { ...prev.transform.request.messages, max_content_length: parseInt(v) || 10000 } } } })); setHasChanges(true) }} />
                    </ConfigRow>
                    <ConfigRow label="截断策略">
                      <ConfigSelect value={config.transform.request.messages.truncate_strategy} onChange={(v) => { setConfig((prev) => ({ ...prev, transform: { ...prev.transform, request: { ...prev.transform.request, messages: { ...prev.transform.request.messages, truncate_strategy: v as 'tail' | 'head' | 'middle' } } } })); setHasChanges(true) }} options={[{ value: 'tail', label: '保留最新' }, { value: 'head', label: '保留最早' }, { value: 'middle', label: '中间截断' }]} />
                    </ConfigRow>
                  </div>
                </ConfigCard>
                <ConfigRow label="统一响应格式" description="将所有 Provider 响应统一为 OpenAI 格式" horizontal>
                  <Toggle checked={config.transform.response.normalize} onChange={(v) => { setConfig((prev) => ({ ...prev, transform: { ...prev.transform, response: { ...prev.transform.response, normalize: v } } })); setHasChanges(true) }} />
                </ConfigRow>
              </div>
            )}

            {/* Cache */}
            {activeSection === 'cache' && (
              <div className="space-y-5">
                <ConfigRow label="启用缓存" horizontal>
                  <Toggle checked={config.cache.enabled} onChange={(v) => { setConfig((prev) => ({ ...prev, cache: { ...prev.cache, enabled: v } })); setHasChanges(true) }} />
                </ConfigRow>
                {config.cache.enabled && (
                  <>
                    <ConfigCard title="精确匹配缓存" icon={Database} defaultOpen>
                      <div className="space-y-4">
                        <ConfigRow label="启用" horizontal>
                          <Toggle checked={config.cache.exact.enabled} onChange={(v) => { setConfig((prev) => ({ ...prev, cache: { ...prev.cache, exact: { ...prev.cache.exact, enabled: v } } })); setHasChanges(true) }} />
                        </ConfigRow>
                        {config.cache.exact.enabled && (
                          <ConfigRow label="TTL (秒)">
                            <ConfigInput type="number" value={config.cache.exact.ttl_secs} onChange={(v) => { setConfig((prev) => ({ ...prev, cache: { ...prev.cache, exact: { ...prev.cache.exact, ttl_secs: parseInt(v) || 3600 } } })); setHasChanges(true) }} className="w-32" />
                          </ConfigRow>
                        )}
                      </div>
                    </ConfigCard>
                    <ConfigCard title="语义缓存" icon={Brain}>
                      <div className="space-y-4">
                        <ConfigRow label="启用" description="相似问题使用缓存" horizontal>
                          <Toggle checked={config.cache.semantic.enabled} onChange={(v) => { setConfig((prev) => ({ ...prev, cache: { ...prev.cache, semantic: { ...prev.cache.semantic, enabled: v } } })); setHasChanges(true) }} />
                        </ConfigRow>
                        {config.cache.semantic.enabled && (
                          <>
                            <ConfigRow label="相似度阈值" description="0-1 之间，越大越严格">
                              <ConfigInput type="number" min={0} max={1} step={0.01} value={config.cache.semantic.similarity_threshold} onChange={(v) => { setConfig((prev) => ({ ...prev, cache: { ...prev.cache, semantic: { ...prev.cache.semantic, similarity_threshold: parseFloat(v) || 0.92 } } })); setHasChanges(true) }} className="w-32" />
                            </ConfigRow>
                            <ConfigRow label="TTL (秒)">
                              <ConfigInput type="number" value={config.cache.semantic.ttl_secs} onChange={(v) => { setConfig((prev) => ({ ...prev, cache: { ...prev.cache, semantic: { ...prev.cache.semantic, ttl_secs: parseInt(v) || 86400 } } })); setHasChanges(true) }} className="w-32" />
                            </ConfigRow>
                          </>
                        )}
                      </div>
                    </ConfigCard>
                  </>
                )}
              </div>
            )}

            {/* Logging */}
            {activeSection === 'logging' && (
              <div className="space-y-5">
                <ConfigRow label="启用日志" horizontal>
                  <Toggle checked={config.logging.enabled} onChange={(v) => { setConfig((prev) => ({ ...prev, logging: { ...prev.logging, enabled: v } })); setHasChanges(true) }} />
                </ConfigRow>
                {config.logging.enabled && (
                  <>
                    <ConfigRow label="日志级别">
                      <div className="flex gap-2 mt-2">
                        {[
                          { id: 'full', label: '完整', desc: '记录全部信息' },
                          { id: 'minimal', label: '精简', desc: '仅记录关键信息' },
                          { id: 'none', label: '关闭', desc: '不记录日志' },
                        ].map((level) => (
                          <button key={level.id} onClick={() => { setConfig((prev) => ({ ...prev, logging: { ...prev.logging, level: level.id as RouteConfig['logging']['level'] } })); setHasChanges(true) }} className={cn('flex-1 p-2.5 rounded-xl border-2 text-left transition-all', config.logging.level === level.id ? 'border-violet-500 bg-violet-50 dark:bg-violet-900/20' : theme.mode === 'light' ? 'border-zinc-200 hover:border-zinc-300' : 'border-zinc-700 hover:border-zinc-600')}>
                            <div className={cn('text-sm font-medium', theme.text_primary)}>{level.label}</div>
                            <div className={cn('text-xs mt-0.5', theme.text_tertiary)}>{level.desc}</div>
                          </button>
                        ))}
                      </div>
                    </ConfigRow>
                    <ConfigCard title="记录内容" icon={FileText} defaultOpen>
                      <div className="grid grid-cols-2 gap-4">
                        {[
                          { key: 'request_body', label: '请求体' },
                          { key: 'response_body', label: '响应体' },
                          { key: 'latency', label: '延迟' },
                          { key: 'tokens', label: 'Token 用量' },
                          { key: 'cost', label: '成本' },
                        ].map((item) => (
                          <div key={item.key} className="flex items-center justify-between">
                            <span className={cn('text-sm', theme.text_primary)}>{item.label}</span>
                            <Toggle checked={config.logging.record[item.key as keyof typeof config.logging.record]} onChange={(v) => { setConfig((prev) => ({ ...prev, logging: { ...prev.logging, record: { ...prev.logging.record, [item.key]: v } } })); setHasChanges(true) }} />
                          </div>
                        ))}
                      </div>
                    </ConfigCard>
                    <ConfigRow label="自动脱敏 PII" description="在日志中自动脱敏隐私信息" horizontal>
                      <Toggle checked={config.logging.redact.pii} onChange={(v) => { setConfig((prev) => ({ ...prev, logging: { ...prev.logging, redact: { ...prev.logging.redact, pii: v } } })); setHasChanges(true) }} />
                    </ConfigRow>
                  </>
                )}
              </div>
            )}
          </div>
        </div>
      </div>

      {/* 底部代码预览 */}
      <div className={cn('mt-4 rounded-xl border overflow-hidden transition-all', theme.mode === 'light' ? 'bg-zinc-900 border-zinc-800' : 'bg-zinc-950 border-zinc-800')}>
        <button onClick={() => setCodeExpanded(!codeExpanded)} className="w-full flex items-center justify-between px-4 py-2 text-zinc-400 hover:text-white transition-colors">
          <div className="flex items-center gap-2">
            <Code size={14} />
            <span className="text-xs font-medium">YAML 预览</span>
          </div>
          {codeExpanded ? <ChevronDown size={14} /> : <ChevronUp size={14} />}
        </button>
        <AnimatePresence>
          {codeExpanded && (
            <motion.div initial={{ height: 0 }} animate={{ height: 200 }} exit={{ height: 0 }} className="overflow-hidden">
              <div className="flex border-t border-zinc-800 h-full">
                <pre className="flex-1 p-4 text-xs text-zinc-300 overflow-auto font-mono leading-relaxed">{configToYaml(config)}</pre>
                <div className="flex flex-col gap-1 p-2 border-l border-zinc-800">
                  <button onClick={handleCopy} className="p-2 rounded hover:bg-zinc-800 text-zinc-400 hover:text-white transition-colors" title="复制">
                    {copied ? <Check size={14} /> : <Copy size={14} />}
                  </button>
                  <button onClick={handleDownload} className="p-2 rounded hover:bg-zinc-800 text-zinc-400 hover:text-white transition-colors" title="下载">
                    <Download size={14} />
                  </button>
                </div>
              </div>
            </motion.div>
          )}
        </AnimatePresence>
      </div>
    </div>
  )
}

// ============ Trace 详情面板 ============

const container = {
  hidden: { opacity: 0 },
  show: { opacity: 1, transition: { staggerChildren: 0.08 } },
}

const item = {
  hidden: { opacity: 0, y: 16 },
  show: { opacity: 1, y: 0 },
}

function TraceDetailPanel({ trace, onClose }: { trace: (typeof traces)['ep_1'][0]; onClose: () => void }) {
  return (
    <motion.div initial={{ opacity: 0, x: 300 }} animate={{ opacity: 1, x: 0 }} exit={{ opacity: 0, x: 300 }} className="fixed inset-y-0 right-0 w-[600px] bg-white shadow-2xl z-50 flex flex-col">
      <div className="p-6 border-b border-ink-100">
        <div className="flex items-center justify-between mb-4">
          <div className="flex items-center gap-3">
            <Badge variant={trace.status === 'success' ? 'success' : 'danger'} dot>
              {trace.status === 'success' ? '成功' : '失败'}
            </Badge>
            <code className="text-sm font-mono text-ink-500">{trace.id}</code>
          </div>
          <button onClick={onClose} className="p-2 hover:bg-ink-100 rounded-lg transition-colors">
            <XCircle size={20} className="text-ink-400" />
          </button>
        </div>
        <div className="grid grid-cols-4 gap-4">
          <div className="text-center p-3 bg-ink-50 rounded-lg">
            <p className="text-xs text-ink-500">延迟</p>
            <p className="font-semibold text-ink-900">{trace.latencyMs}ms</p>
          </div>
          <div className="text-center p-3 bg-ink-50 rounded-lg">
            <p className="text-xs text-ink-500">Tokens</p>
            <p className="font-semibold text-ink-900">{trace.tokens.total}</p>
          </div>
          <div className="text-center p-3 bg-ink-50 rounded-lg">
            <p className="text-xs text-ink-500">成本</p>
            <p className="font-semibold text-ink-900">¥{trace.cost}</p>
          </div>
          <div className="text-center p-3 bg-ink-50 rounded-lg">
            <p className="text-xs text-ink-500">模型</p>
            <p className="font-semibold text-ink-900 text-xs">{trace.model}</p>
          </div>
        </div>
      </div>
      <div className="flex-1 overflow-y-auto p-6 space-y-6">
        <Card className="p-4">
          <h4 className="font-medium text-ink-900 mb-3">调用信息</h4>
          <div className="grid grid-cols-2 gap-4 text-sm">
            <div>
              <span className="text-ink-500">时间:</span>
              <span className="ml-2 text-ink-900">{new Date(trace.timestamp).toLocaleString('zh-CN')}</span>
            </div>
            <div>
              <span className="text-ink-500">Provider:</span>
              <span className="ml-2 text-ink-900">{trace.provider}</span>
            </div>
            <div>
              <span className="text-ink-500">API Key:</span>
              <code className="ml-2 text-ink-900 font-mono text-xs bg-ink-50 px-2 py-0.5 rounded">{trace.apiKey}</code>
            </div>
            <div>
              <span className="text-ink-500">用户:</span>
              <span className="ml-2 text-ink-900">{trace.user}</span>
            </div>
          </div>
        </Card>
        <Card className="p-4">
          <div className="flex items-center justify-between mb-3">
            <h4 className="font-medium text-ink-900">System Prompt</h4>
            <button className="p-1 hover:bg-ink-100 rounded transition-colors">
              <Copy size={14} className="text-ink-400" />
            </button>
          </div>
          <pre className="text-sm text-ink-700 bg-ink-50 p-4 rounded-lg overflow-x-auto whitespace-pre-wrap font-mono">{trace.request.systemPrompt}</pre>
        </Card>
        <Card className="p-4">
          <div className="flex items-center justify-between mb-3">
            <h4 className="font-medium text-ink-900 flex items-center gap-2">
              <MessageSquare size={16} className="text-accent-500" />
              Input
            </h4>
            <Badge variant="neutral" size="sm">{trace.tokens.prompt} tokens</Badge>
          </div>
          {trace.request.messages.map((msg, idx) => (
            <div key={idx} className="mb-2">
              <Badge variant="info" size="sm" className="mb-2">{msg.role}</Badge>
              <p className="text-sm text-ink-700 bg-ink-50 p-4 rounded-lg whitespace-pre-wrap">{msg.content}</p>
            </div>
          ))}
        </Card>
        <Card className="p-4">
          <div className="flex items-center justify-between mb-3">
            <h4 className="font-medium text-ink-900 flex items-center gap-2">
              <Zap size={16} className="text-success-500" />
              Output
            </h4>
            <div className="flex items-center gap-2">
              <Badge variant="neutral" size="sm">{trace.tokens.completion} tokens</Badge>
              <Badge variant={trace.response.finish_reason === 'stop' ? 'success' : 'warning'} size="sm">{trace.response.finish_reason}</Badge>
            </div>
          </div>
          <p className="text-sm text-ink-700 bg-ink-50 p-4 rounded-lg whitespace-pre-wrap">{trace.response.content}</p>
        </Card>
        <Card className="p-4">
          <h4 className="font-medium text-ink-900 mb-3 flex items-center gap-2">
            <Settings size={16} className="text-accent-600" />
            请求参数
          </h4>
          <div className="grid grid-cols-2 gap-3">
            {Object.entries(trace.request.parameters).map(([key, value]) => (
              <div key={key} className="flex items-center justify-between p-2 bg-ink-50 rounded-lg">
                <span className="text-sm text-ink-500">{key}</span>
                <code className="text-sm font-mono text-ink-900">{String(value)}</code>
              </div>
            ))}
          </div>
        </Card>
        <Card className="p-4">
          <h4 className="font-medium text-ink-900 mb-3 flex items-center gap-2">
            <Shield size={16} className="text-warning-500" />
            Guardrail 检测结果
          </h4>
          <div className="space-y-2">
            <div className="flex items-center justify-between p-3 bg-ink-50 rounded-lg">
              <span className="text-sm text-ink-700">PII 检测</span>
              {trace.guardrails.pii_detected ? (
                <Badge variant="warning" size="sm">已检测 (已{trace.guardrails.pii_action === 'masked' ? '脱敏' : '阻断'})</Badge>
              ) : (
                <Badge variant="success" size="sm">未检测到</Badge>
              )}
            </div>
            <div className="flex items-center justify-between p-3 bg-ink-50 rounded-lg">
              <span className="text-sm text-ink-700">注入攻击</span>
              {trace.guardrails.injection_detected ? <Badge variant="danger" size="sm">已检测</Badge> : <Badge variant="success" size="sm">未检测到</Badge>}
            </div>
            <div className="flex items-center justify-between p-3 bg-ink-50 rounded-lg">
              <span className="text-sm text-ink-700">内容安全分数</span>
              <Badge variant={trace.guardrails.toxicity_score > 0.3 ? 'warning' : 'success'} size="sm">{(trace.guardrails.toxicity_score * 100).toFixed(1)}%</Badge>
            </div>
          </div>
        </Card>
      </div>
    </motion.div>
  )
}

// ============ 主组件 ============

export function EndpointDetail({ endpointId, onBack }: EndpointDetailProps) {
  const [activeTab, setActiveTab] = useState('traces')
  const [searchQuery, setSearchQuery] = useState('')
  const [selectedTrace, setSelectedTrace] = useState<(typeof traces)['ep_1'][0] | null>(null)
  const [statusFilter, setStatusFilter] = useState<'all' | 'success' | 'error'>('all')

  const endpoint = endpoints.find((ep) => ep.id === endpointId)
  const endpointTraces = traces[endpointId] || []
  const enabledGuardrails = endpointGuardrails[endpointId] || []

  const tabs = [
    { id: 'traces', label: '调用记录' },
    { id: 'config', label: '路由配置' },
    { id: 'guardrails', label: 'Guardrails' },
  ]

  const filteredTraces = useMemo(() => {
    return endpointTraces
      .filter((t) => {
        if (statusFilter !== 'all' && t.status !== statusFilter) return false
        if (searchQuery) {
          const query = searchQuery.toLowerCase()
          return t.user.toLowerCase().includes(query) || t.apiKey.toLowerCase().includes(query) || t.model.toLowerCase().includes(query)
        }
        return true
      })
      .sort((a, b) => new Date(b.timestamp).getTime() - new Date(a.timestamp).getTime())
  }, [endpointTraces, statusFilter, searchQuery])

  const stats = useMemo(() => {
    const totalRequests = endpointTraces.length
    const successCount = endpointTraces.filter((t) => t.status === 'success').length
    const totalTokens = endpointTraces.reduce((sum, t) => sum + t.tokens.total, 0)
    const totalCost = endpointTraces.reduce((sum, t) => sum + parseFloat(t.cost), 0)
    const avgLatency = endpointTraces.reduce((sum, t) => sum + t.latencyMs, 0) / totalRequests
    return { totalRequests, successRate: ((successCount / totalRequests) * 100).toFixed(1), totalTokens, totalCost: totalCost.toFixed(2), avgLatency: avgLatency.toFixed(0) }
  }, [endpointTraces])

  if (!endpoint) {
    return (
      <div className="text-center py-12">
        <p className="text-ink-500">Endpoint 不存在</p>
        <Button onClick={onBack} className="mt-4">返回列表</Button>
      </div>
    )
  }

  return (
    <div>
      <PageHeader
        title={
          <div className="flex items-center gap-3">
            <button onClick={onBack} className="p-2 hover:bg-ink-100 rounded-lg transition-colors">
              <ArrowLeft size={20} className="text-ink-600" />
            </button>
            <span>{endpoint.name}</span>
            <Badge variant="neutral" className="font-mono">{endpoint.model}</Badge>
          </div>
        }
        description={`Provider: ${endpoint.provider}`}
        action={
          <Button variant="secondary" icon={<Download size={18} />}>导出日志</Button>
        }
        tabs={<Tabs tabs={tabs} activeTab={activeTab} onChange={setActiveTab} className="mt-4" />}
      />

      <motion.div key={activeTab} variants={container} initial="hidden" animate="show" className="space-y-6">
        {activeTab === 'traces' && (
          <>
            <div className="grid grid-cols-2 md:grid-cols-5 gap-4">
              <motion.div variants={item}><StatCard title="总请求数" value={formatNumber(stats.totalRequests)} icon={<Activity size={20} />} /></motion.div>
              <motion.div variants={item}><StatCard title="成功率" value={`${stats.successRate}%`} icon={<CheckCircle size={20} />} /></motion.div>
              <motion.div variants={item}><StatCard title="平均延迟" value={`${stats.avgLatency}ms`} icon={<Clock size={20} />} /></motion.div>
              <motion.div variants={item}><StatCard title="总 Tokens" value={formatNumber(stats.totalTokens)} icon={<Zap size={20} />} /></motion.div>
              <motion.div variants={item}><StatCard title="总成本" value={`¥${stats.totalCost}`} icon={<DollarSign size={20} />} /></motion.div>
            </div>

            <motion.div variants={item} className="flex items-center gap-4">
              <div className="flex-1 max-w-md">
                <UIInput placeholder="搜索用户、API Key、模型..." value={searchQuery} onChange={(e) => setSearchQuery(e.target.value)} icon={<Search size={18} />} />
              </div>
              <div className="flex items-center gap-2">
                <Button variant={statusFilter === 'all' ? 'primary' : 'secondary'} size="sm" onClick={() => setStatusFilter('all')}>全部</Button>
                <Button variant={statusFilter === 'success' ? 'primary' : 'secondary'} size="sm" onClick={() => setStatusFilter('success')}>成功</Button>
                <Button variant={statusFilter === 'error' ? 'primary' : 'secondary'} size="sm" onClick={() => setStatusFilter('error')}>失败</Button>
              </div>
              <Button variant="secondary" icon={<RefreshCw size={16} />} size="sm">刷新</Button>
            </motion.div>

            <motion.div variants={item}>
              <Card className="overflow-hidden">
                <Table>
                  <TableHeader>
                    <TableRow hover={false}>
                      <TableHead>时间</TableHead>
                      <TableHead>状态</TableHead>
                      <TableHead>用户</TableHead>
                      <TableHead>API Key</TableHead>
                      <TableHead>模型</TableHead>
                      <TableHead align="right">延迟</TableHead>
                      <TableHead align="right">Tokens</TableHead>
                      <TableHead align="right">成本</TableHead>
                      <TableHead align="center">操作</TableHead>
                    </TableRow>
                  </TableHeader>
                  <TableBody>
                    {filteredTraces.slice(0, 20).map((trace) => (
                      <TableRow key={trace.id} className="cursor-pointer" onClick={() => setSelectedTrace(trace)}>
                        <TableCell className="text-ink-600 text-sm">{new Date(trace.timestamp).toLocaleString('zh-CN', { month: '2-digit', day: '2-digit', hour: '2-digit', minute: '2-digit', second: '2-digit' })}</TableCell>
                        <TableCell>{trace.status === 'success' ? <Badge variant="success" dot size="sm">成功</Badge> : <Badge variant="danger" dot size="sm">失败</Badge>}</TableCell>
                        <TableCell className="font-medium text-ink-900">{trace.user}</TableCell>
                        <TableCell><code className="text-xs font-mono text-ink-500 bg-ink-50 px-2 py-0.5 rounded">{trace.apiKey}</code></TableCell>
                        <TableCell><Badge variant="neutral" size="sm">{trace.model}</Badge></TableCell>
                        <TableCell align="right" className="font-mono text-sm">{trace.latencyMs}ms</TableCell>
                        <TableCell align="right" className="font-mono text-sm">{formatNumber(trace.tokens.total)}</TableCell>
                        <TableCell align="right" className="font-mono text-sm">¥{trace.cost}</TableCell>
                        <TableCell align="center">
                          <button className="p-1 hover:bg-ink-100 rounded transition-colors" onClick={(e) => { e.stopPropagation(); setSelectedTrace(trace) }}>
                            <Eye size={16} className="text-ink-400" />
                          </button>
                        </TableCell>
                      </TableRow>
                    ))}
                  </TableBody>
                </Table>
              </Card>
            </motion.div>

            {filteredTraces.length > 20 && <div className="text-center text-sm text-ink-500">显示前 20 条，共 {filteredTraces.length} 条记录</div>}
          </>
        )}

        {activeTab === 'config' && (
          <motion.div variants={item}>
            <RouteConfigPanel endpoint={endpoint} />
          </motion.div>
        )}

        {activeTab === 'guardrails' && (
          <motion.div variants={item}>
            <Card className="p-6">
              <h3 className="font-semibold text-ink-900 mb-4">已启用的 Guardrails</h3>
              <div className="space-y-4">
                {guardrailRules
                  .filter((rule) => enabledGuardrails.includes(rule.id))
                  .map((rule) => (
                    <div key={rule.id} className="flex items-start justify-between p-4 bg-ink-50 rounded-lg">
                      <div className="flex items-start gap-4">
                        <div className="p-2 rounded-lg bg-success-500/10">
                          <Shield size={20} className="text-success-500" />
                        </div>
                        <div>
                          <h4 className="font-medium text-ink-900">{rule.name}</h4>
                          <p className="text-sm text-ink-500 mt-0.5">{rule.description}</p>
                          <div className="flex items-center gap-2 mt-2">
                            <Badge variant="info" size="sm">{rule.type}</Badge>
                            <Badge variant={rule.action === 'block' ? 'danger' : 'warning'} size="sm">{rule.action === 'block' ? '阻断' : rule.action === 'mask' ? '脱敏' : rule.action}</Badge>
                          </div>
                        </div>
                      </div>
                      <Badge variant="success" dot>启用</Badge>
                    </div>
                  ))}

                {enabledGuardrails.length === 0 && (
                  <div className="text-center py-8 text-ink-500">
                    <Shield size={40} className="mx-auto mb-3 text-ink-300" />
                    <p>尚未配置任何 Guardrail</p>
                    <Button className="mt-4" size="sm">配置 Guardrails</Button>
                  </div>
                )}
              </div>

              <div className="mt-6 pt-6 border-t border-ink-100">
                <h4 className="font-medium text-ink-900 mb-3">可用但未启用</h4>
                <div className="space-y-3">
                  {guardrailRules
                    .filter((rule) => !enabledGuardrails.includes(rule.id))
                    .map((rule) => (
                      <div key={rule.id} className="flex items-center justify-between p-3 border border-ink-200 rounded-lg">
                        <div className="flex items-center gap-3">
                          <Shield size={16} className="text-ink-400" />
                          <span className="text-ink-700">{rule.name}</span>
                        </div>
                        <Button variant="ghost" size="sm">启用</Button>
                      </div>
                    ))}
                </div>
              </div>
            </Card>
          </motion.div>
        )}
      </motion.div>

      {selectedTrace && (
        <>
          <div className="fixed inset-0 bg-black/30 z-40" onClick={() => setSelectedTrace(null)} />
          <TraceDetailPanel trace={selectedTrace} onClose={() => setSelectedTrace(null)} />
        </>
      )}
    </div>
  )
}
