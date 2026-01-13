import React, { useState } from 'react'
import { motion } from 'framer-motion'
import {
  ShieldCheck,
  Plus,
  Search,
  Edit2,
  Trash2,
  ToggleLeft,
  ToggleRight,
  AlertTriangle,
  Eye,
  EyeOff,
  Lock,
  Ban,
  FileText,
  Zap,
  MessageSquare,
  Settings,
  Info,
  ChevronRight,
} from 'lucide-react'
import { Card, CardHeader, CardTitle, CardContent } from '@/components/ui/Card'
import { Button } from '@/components/ui/Button'
import { Badge } from '@/components/ui/Badge'
import { Input } from '@/components/ui/Input'
import { Toggle } from '@/components/ui/Toggle'
import { Modal, ModalFooter } from '@/components/ui/Modal'
import { PageHeader } from '@/components/layout/PageHeader'
import { guardrailRules, endpointGuardrails, endpoints } from '@/lib/mockData'

const container = {
  hidden: { opacity: 0 },
  show: {
    opacity: 1,
    transition: { staggerChildren: 0.08 },
  },
}

const item = {
  hidden: { opacity: 0, y: 16 },
  show: { opacity: 1, y: 0 },
}

// Icon mapping for guardrail types
const typeIcons: Record<string, React.ElementType> = {
  pii: Eye,
  keyword: Ban,
  injection: AlertTriangle,
  content: ShieldCheck,
  length: FileText,
  topic: MessageSquare,
}

const typeLabels: Record<string, string> = {
  pii: 'PII 检测',
  keyword: '关键词过滤',
  injection: '注入检测',
  content: '内容审核',
  length: '长度限制',
  topic: '话题限制',
}

const actionLabels: Record<string, { label: string; variant: 'danger' | 'warning' | 'info' }> = {
  block: { label: '阻断', variant: 'danger' },
  mask: { label: '脱敏', variant: 'warning' },
  truncate: { label: '截断', variant: 'info' },
  warn: { label: '警告', variant: 'warning' },
}

export function Guardrails() {
  const [rules, setRules] = useState(guardrailRules)
  const [searchQuery, setSearchQuery] = useState('')
  const [selectedRule, setSelectedRule] = useState<typeof guardrailRules[0] | null>(null)
  const [isCreateModalOpen, setIsCreateModalOpen] = useState(false)

  const filteredRules = rules.filter(
    rule =>
      rule.name.toLowerCase().includes(searchQuery.toLowerCase()) ||
      rule.description.toLowerCase().includes(searchQuery.toLowerCase())
  )

  const toggleRule = (id: string) => {
    setRules(prev =>
      prev.map(rule =>
        rule.id === id ? { ...rule, enabled: !rule.enabled } : rule
      )
    )
  }

  const getUsageCount = (ruleId: string) => {
    return Object.values(endpointGuardrails).filter(guards => guards.includes(ruleId)).length
  }

  return (
    <div>
      <PageHeader
        title="Guardrails"
        description="配置和管理安全护栏规则"
        action={
          <Button icon={<Plus size={18} />} onClick={() => setIsCreateModalOpen(true)}>
            创建规则
          </Button>
        }
      />

      <motion.div
        variants={container}
        initial="hidden"
        animate="show"
        className="space-y-6"
      >
        {/* Overview Stats */}
        <div className="grid grid-cols-2 md:grid-cols-4 gap-4">
          <motion.div variants={item}>
            <Card className="p-5">
              <div className="flex items-center gap-3">
                <div className="p-2 rounded-lg bg-accent-500/10">
                  <ShieldCheck size={20} className="text-accent-500" />
                </div>
                <div>
                  <p className="text-2xl font-bold text-ink-900">{rules.length}</p>
                  <p className="text-sm text-ink-500">总规则数</p>
                </div>
              </div>
            </Card>
          </motion.div>
          <motion.div variants={item}>
            <Card className="p-5">
              <div className="flex items-center gap-3">
                <div className="p-2 rounded-lg bg-success-500/10">
                  <ToggleRight size={20} className="text-success-500" />
                </div>
                <div>
                  <p className="text-2xl font-bold text-ink-900">
                    {rules.filter(r => r.enabled).length}
                  </p>
                  <p className="text-sm text-ink-500">已启用</p>
                </div>
              </div>
            </Card>
          </motion.div>
          <motion.div variants={item}>
            <Card className="p-5">
              <div className="flex items-center gap-3">
                <div className="p-2 rounded-lg bg-warning-500/10">
                  <AlertTriangle size={20} className="text-warning-500" />
                </div>
                <div>
                  <p className="text-2xl font-bold text-ink-900">156</p>
                  <p className="text-sm text-ink-500">今日触发</p>
                </div>
              </div>
            </Card>
          </motion.div>
          <motion.div variants={item}>
            <Card className="p-5">
              <div className="flex items-center gap-3">
                <div className="p-2 rounded-lg bg-error-500/10">
                  <Ban size={20} className="text-error-500" />
                </div>
                <div>
                  <p className="text-2xl font-bold text-ink-900">23</p>
                  <p className="text-sm text-ink-500">已阻断</p>
                </div>
              </div>
            </Card>
          </motion.div>
        </div>

        {/* Search */}
        <motion.div variants={item} className="flex items-center gap-4">
          <div className="flex-1 max-w-md">
            <Input
              placeholder="搜索规则..."
              value={searchQuery}
              onChange={(e) => setSearchQuery(e.target.value)}
              icon={<Search size={18} />}
            />
          </div>
        </motion.div>

        {/* Rules List */}
        <motion.div variants={item} className="space-y-4">
          {filteredRules.map(rule => {
            const Icon = typeIcons[rule.type] || ShieldCheck
            const usageCount = getUsageCount(rule.id)

            return (
              <Card
                key={rule.id}
                hover
                className="p-6 group"
              >
                <div className="flex items-start justify-between">
                  <div className="flex items-start gap-4">
                    <div className={`p-3 rounded-lg ${
                      rule.enabled ? 'bg-accent-500/10 text-accent-500' : 'bg-ink-100 text-ink-400'
                    }`}>
                      <Icon size={24} />
                    </div>
                    <div className="flex-1">
                      <div className="flex items-center gap-3 mb-1">
                        <h3 className="font-semibold text-ink-900">{rule.name}</h3>
                        <Badge variant={typeLabels[rule.type] ? 'info' : 'neutral'} size="sm">
                          {typeLabels[rule.type] || rule.type}
                        </Badge>
                        <Badge
                          variant={actionLabels[rule.action]?.variant || 'neutral'}
                          size="sm"
                        >
                          {actionLabels[rule.action]?.label || rule.action}
                        </Badge>
                      </div>
                      <p className="text-sm text-ink-500 mb-3">{rule.description}</p>

                      {/* Config Preview */}
                      <div className="flex flex-wrap gap-2">
                        {rule.type === 'pii' && rule.config.entities && (
                          <>
                            <span className="text-xs text-ink-500">检测实体:</span>
                            {rule.config.entities.slice(0, 3).map((entity: string) => (
                              <Badge key={entity} variant="neutral" size="sm">
                                {entity}
                              </Badge>
                            ))}
                            {rule.config.entities.length > 3 && (
                              <Badge variant="neutral" size="sm">
                                +{rule.config.entities.length - 3}
                              </Badge>
                            )}
                          </>
                        )}
                        {rule.type === 'keyword' && rule.config.keywords && (
                          <>
                            <span className="text-xs text-ink-500">关键词:</span>
                            {rule.config.keywords.slice(0, 3).map((kw: string) => (
                              <Badge key={kw} variant="neutral" size="sm">
                                {kw}
                              </Badge>
                            ))}
                          </>
                        )}
                        {rule.type === 'content' && rule.config.categories && (
                          <>
                            <span className="text-xs text-ink-500">审核类别:</span>
                            {rule.config.categories.slice(0, 3).map((cat: string) => (
                              <Badge key={cat} variant="neutral" size="sm">
                                {cat}
                              </Badge>
                            ))}
                          </>
                        )}
                      </div>

                      {/* Usage */}
                      <div className="flex items-center gap-4 mt-3 text-xs text-ink-400">
                        <span>被 {usageCount} 个 Endpoint 使用</span>
                      </div>
                    </div>
                  </div>

                  {/* Actions */}
                  <div className="flex items-center gap-3">
                    <Toggle
                      checked={rule.enabled}
                      onChange={() => toggleRule(rule.id)}
                    />
                    <div className="flex items-center gap-1 opacity-0 group-hover:opacity-100 transition-opacity">
                      <button
                        onClick={() => setSelectedRule(rule)}
                        className="p-2 text-ink-400 hover:text-accent-500 hover:bg-accent-500/5 rounded-lg transition-colors"
                      >
                        <Settings size={18} />
                      </button>
                      <button className="p-2 text-ink-400 hover:text-error-500 hover:bg-error-500/5 rounded-lg transition-colors">
                        <Trash2 size={18} />
                      </button>
                    </div>
                  </div>
                </div>
              </Card>
            )
          })}
        </motion.div>

        {/* Info Card */}
        <motion.div variants={item}>
          <Card className="p-5 bg-accent-500/5 border-accent-500/20">
            <div className="flex items-start gap-3">
              <Info size={20} className="text-accent-500 shrink-0 mt-0.5" />
              <div>
                <h4 className="font-medium text-ink-900 mb-1">关于 Guardrails</h4>
                <p className="text-sm text-ink-600">
                  Guardrails 是一组安全规则，用于在请求和响应阶段检测和处理潜在风险。
                  您可以将规则应用到特定的 Endpoint，实现细粒度的安全控制。
                </p>
              </div>
            </div>
          </Card>
        </motion.div>
      </motion.div>

      {/* Rule Detail Modal */}
      {selectedRule && (
        <Modal
          isOpen={!!selectedRule}
          onClose={() => setSelectedRule(null)}
          title={selectedRule.name}
          description="配置规则详情"
          size="lg"
        >
          <div className="space-y-6">
            <div>
              <label className="block text-sm font-medium text-ink-700 mb-2">
                规则类型
              </label>
              <Badge variant="info">{typeLabels[selectedRule.type]}</Badge>
            </div>

            <div>
              <label className="block text-sm font-medium text-ink-700 mb-2">
                触发动作
              </label>
              <div className="flex gap-2">
                {['block', 'mask', 'warn'].map(action => (
                  <button
                    key={action}
                    className={`px-4 py-2 rounded-lg text-sm font-medium transition-colors ${
                      selectedRule.action === action
                        ? 'bg-accent-500 text-white'
                        : 'bg-ink-100 text-ink-600 hover:bg-ink-200'
                    }`}
                  >
                    {actionLabels[action]?.label || action}
                  </button>
                ))}
              </div>
            </div>

            <div>
              <label className="block text-sm font-medium text-ink-700 mb-2">
                配置详情
              </label>
              <pre className="bg-ink-50 p-4 rounded-lg text-sm font-mono overflow-x-auto">
                {JSON.stringify(selectedRule.config, null, 2)}
              </pre>
            </div>

            <div>
              <label className="block text-sm font-medium text-ink-700 mb-2">
                已应用到的 Endpoints
              </label>
              <div className="space-y-2">
                {endpoints
                  .filter(ep => endpointGuardrails[ep.id]?.includes(selectedRule.id))
                  .map(ep => (
                    <div
                      key={ep.id}
                      className="flex items-center justify-between p-3 bg-ink-50 rounded-lg"
                    >
                      <div className="flex items-center gap-2">
                        <div className="w-2 h-2 rounded-full bg-success-500" />
                        <span className="font-medium text-ink-900">{ep.name}</span>
                        <Badge variant="neutral" size="sm">{ep.model}</Badge>
                      </div>
                      <ChevronRight size={16} className="text-ink-400" />
                    </div>
                  ))}
              </div>
            </div>
          </div>

          <ModalFooter>
            <Button variant="secondary" onClick={() => setSelectedRule(null)}>
              取消
            </Button>
            <Button>
              保存更改
            </Button>
          </ModalFooter>
        </Modal>
      )}

      {/* Create Modal */}
      <Modal
        isOpen={isCreateModalOpen}
        onClose={() => setIsCreateModalOpen(false)}
        title="创建 Guardrail 规则"
        description="配置新的安全护栏规则"
        size="lg"
      >
        <div className="space-y-6">
          <Input
            label="规则名称"
            placeholder="例如: 企业敏感词过滤"
          />

          <div>
            <label className="block text-sm font-medium text-ink-700 mb-2">
              规则类型
            </label>
            <div className="grid grid-cols-3 gap-2">
              {Object.entries(typeLabels).map(([type, label]) => {
                const Icon = typeIcons[type]
                return (
                  <button
                    key={type}
                    className="p-3 border border-ink-200 rounded-lg hover:border-accent-500 hover:bg-accent-500/5 transition-colors text-left"
                  >
                    <Icon size={20} className="text-ink-600 mb-2" />
                    <p className="text-sm font-medium text-ink-900">{label}</p>
                  </button>
                )
              })}
            </div>
          </div>

          <div>
            <label className="block text-sm font-medium text-ink-700 mb-2">
              触发动作
            </label>
            <div className="flex gap-2">
              <button className="px-4 py-2 rounded-lg text-sm font-medium bg-error-500/10 text-error-500 border border-error-500/20">
                阻断请求
              </button>
              <button className="px-4 py-2 rounded-lg text-sm font-medium bg-ink-100 text-ink-600 hover:bg-ink-200">
                脱敏处理
              </button>
              <button className="px-4 py-2 rounded-lg text-sm font-medium bg-ink-100 text-ink-600 hover:bg-ink-200">
                仅警告
              </button>
            </div>
          </div>

          <Input
            label="描述"
            placeholder="描述这个规则的用途..."
          />
        </div>

        <ModalFooter>
          <Button variant="secondary" onClick={() => setIsCreateModalOpen(false)}>
            取消
          </Button>
          <Button>
            创建规则
          </Button>
        </ModalFooter>
      </Modal>
    </div>
  )
}
