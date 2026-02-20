import React, { useState } from 'react'
import { motion } from 'framer-motion'
import {
  FileText,
  Plus,
  Search,
  Edit2,
  Trash2,
  Copy,
  Play,
  Star,
  Clock,
  User,
  Code,
  Layers,
  CheckCircle,
  XCircle,
  TrendingUp,
  Zap,
  Activity,
  BarChart3,
  Eye,
  GitBranch,
  Tag,
} from 'lucide-react'
import { Card, CardHeader, CardTitle, CardContent, StatCard } from '@/components/ui/Card'
import { Button } from '@/components/ui/Button'
import { Badge } from '@/components/ui/Badge'
import { Input } from '@/components/ui/Input'
import { Tabs } from '@/components/ui/Tabs'
import { Progress } from '@/components/ui/Progress'
import { Modal, ModalFooter } from '@/components/ui/Modal'
import { Table, TableHeader, TableBody, TableRow, TableHead, TableCell } from '@/components/ui/Table'
import { PageHeader } from '@/components/layout/PageHeader'
import { formatNumber } from '@/lib/utils'
import { prompts, promptPartials, promptEvaluations } from '@/lib/mockData'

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

interface PromptsProps {
  activeTab: 'library' | 'partials' | 'eval'
  onTabChange: (tab: 'library' | 'partials' | 'eval') => void
}

const categoryLabels: Record<string, { label: string; color: string }> = {
  development: { label: '开发', color: 'bg-accent-500' },
  analytics: { label: '分析', color: 'bg-accent-600' },
  support: { label: '客服', color: 'bg-success-500' },
  marketing: { label: '营销', color: 'bg-warning-500' },
}

export function Prompts({ activeTab, onTabChange }: PromptsProps) {
  const [searchQuery, setSearchQuery] = useState('')
  const [selectedPrompt, setSelectedPrompt] = useState<typeof prompts[0] | null>(null)
  const [selectedPartial, setSelectedPartial] = useState<typeof promptPartials[0] | null>(null)
  const [selectedEval, setSelectedEval] = useState<typeof promptEvaluations[0] | null>(null)

  const tabs = [
    { id: 'library' as const, label: '模板库' },
    { id: 'partials' as const, label: 'Partials' },
    { id: 'eval' as const, label: '测评' },
  ]

  const filteredPrompts = prompts.filter(
    p => p.name.toLowerCase().includes(searchQuery.toLowerCase()) ||
         p.description.toLowerCase().includes(searchQuery.toLowerCase())
  )

  const filteredPartials = promptPartials.filter(
    p => p.name.toLowerCase().includes(searchQuery.toLowerCase()) ||
         p.description.toLowerCase().includes(searchQuery.toLowerCase())
  )

  return (
    <div>
      <PageHeader
        title="Prompt 管理"
        description="管理 Prompt 模板、可复用片段和测评"
        action={
          <Button icon={<Plus size={18} />}>
            {activeTab === 'library' ? '创建模板' : activeTab === 'partials' ? '创建 Partial' : '新建测评'}
          </Button>
        }
        tabs={
          <Tabs
            tabs={tabs}
            activeTab={activeTab}
            onChange={(id) => onTabChange(id as 'library' | 'partials' | 'eval')}
            className="mt-4"
          />
        }
      />

      <motion.div
        key={activeTab}
        variants={container}
        initial="hidden"
        animate="show"
        className="space-y-6"
      >
        {activeTab === 'library' && (
          <PromptLibrary
            prompts={filteredPrompts}
            searchQuery={searchQuery}
            onSearchChange={setSearchQuery}
            onSelect={setSelectedPrompt}
          />
        )}

        {activeTab === 'partials' && (
          <PartialsList
            partials={filteredPartials}
            searchQuery={searchQuery}
            onSearchChange={setSearchQuery}
            onSelect={setSelectedPartial}
          />
        )}

        {activeTab === 'eval' && (
          <EvaluationList
            evaluations={promptEvaluations}
            onSelect={setSelectedEval}
          />
        )}
      </motion.div>

      {/* Prompt Detail Modal */}
      {selectedPrompt && (
        <Modal
          isOpen={!!selectedPrompt}
          onClose={() => setSelectedPrompt(null)}
          title={selectedPrompt.name}
          description={selectedPrompt.description}
          size="xl"
        >
          <div className="space-y-6">
            <div className="flex items-center gap-4">
              <Badge variant="info">
                {categoryLabels[selectedPrompt.category]?.label || selectedPrompt.category}
              </Badge>
              <Badge variant="neutral">
                <GitBranch size={12} className="mr-1" />
                v{selectedPrompt.version}
              </Badge>
              <span className="text-sm text-ink-500">
                更新于 {selectedPrompt.updatedAt}
              </span>
            </div>

            <div>
              <label className="block text-sm font-medium text-ink-700 mb-2">
                Prompt 内容
              </label>
              <pre className="bg-ink-900 text-ink-100 p-4 rounded-lg text-sm font-mono overflow-x-auto whitespace-pre-wrap">
                {selectedPrompt.content}
              </pre>
            </div>

            {selectedPrompt.variables.length > 0 && (
              <div>
                <label className="block text-sm font-medium text-ink-700 mb-2">
                  变量
                </label>
                <div className="flex flex-wrap gap-2">
                  {selectedPrompt.variables.map(v => (
                    <Badge key={v} variant="neutral">
                      <Code size={12} className="mr-1" />
                      {`{{${v}}}`}
                    </Badge>
                  ))}
                </div>
              </div>
            )}

            <div className="grid grid-cols-3 gap-4">
              <div className="p-3 bg-ink-50 rounded-lg text-center">
                <p className="text-2xl font-bold text-ink-900">
                  {formatNumber(selectedPrompt.usageCount)}
                </p>
                <p className="text-sm text-ink-500">使用次数</p>
              </div>
              <div className="p-3 bg-ink-50 rounded-lg text-center">
                <div className="flex items-center justify-center gap-1">
                  <Star size={18} className="text-warning-500 fill-warning-500" />
                  <span className="text-2xl font-bold text-ink-900">
                    {selectedPrompt.avgScore}
                  </span>
                </div>
                <p className="text-sm text-ink-500">平均评分</p>
              </div>
              <div className="p-3 bg-ink-50 rounded-lg text-center">
                <p className="text-2xl font-bold text-ink-900">
                  {selectedPrompt.creatorName}
                </p>
                <p className="text-sm text-ink-500">创建者</p>
              </div>
            </div>
          </div>

          <ModalFooter>
            <Button variant="secondary" onClick={() => setSelectedPrompt(null)}>
              关闭
            </Button>
            <Button variant="secondary" icon={<Copy size={16} />}>
              复制
            </Button>
            <Button icon={<Play size={16} />}>
              在 Playground 测试
            </Button>
          </ModalFooter>
        </Modal>
      )}

      {/* Partial Detail Modal */}
      {selectedPartial && (
        <Modal
          isOpen={!!selectedPartial}
          onClose={() => setSelectedPartial(null)}
          title={selectedPartial.name}
          description={selectedPartial.description}
          size="lg"
        >
          <div className="space-y-6">
            <div>
              <label className="block text-sm font-medium text-ink-700 mb-2">
                Partial 内容
              </label>
              <pre className="bg-ink-900 text-ink-100 p-4 rounded-lg text-sm font-mono overflow-x-auto whitespace-pre-wrap">
                {selectedPartial.content}
              </pre>
            </div>

            <div>
              <label className="block text-sm font-medium text-ink-700 mb-2">
                使用方式
              </label>
              <code className="block bg-ink-50 p-3 rounded-lg text-sm font-mono text-accent-500">
                {`{{#include ${selectedPartial.name}}}`}
              </code>
            </div>

            {selectedPartial.usedInPrompts.length > 0 && (
              <div>
                <label className="block text-sm font-medium text-ink-700 mb-2">
                  被以下 Prompt 使用
                </label>
                <div className="space-y-2">
                  {selectedPartial.usedInPrompts.map(promptId => {
                    const prompt = prompts.find(p => p.id === promptId)
                    return prompt ? (
                      <div
                        key={promptId}
                        className="flex items-center justify-between p-3 bg-ink-50 rounded-lg"
                      >
                        <span className="font-medium text-ink-900">{prompt.name}</span>
                        <Badge variant="neutral" size="sm">v{prompt.version}</Badge>
                      </div>
                    ) : null
                  })}
                </div>
              </div>
            )}
          </div>

          <ModalFooter>
            <Button variant="secondary" onClick={() => setSelectedPartial(null)}>
              关闭
            </Button>
            <Button variant="secondary" icon={<Edit2 size={16} />}>
              编辑
            </Button>
          </ModalFooter>
        </Modal>
      )}

      {/* Evaluation Detail Modal */}
      {selectedEval && (
        <Modal
          isOpen={!!selectedEval}
          onClose={() => setSelectedEval(null)}
          title={`${selectedEval.promptName} 测评结果`}
          description={`运行于 ${selectedEval.runAt}`}
          size="xl"
        >
          <div className="space-y-6">
            {/* Metrics */}
            <div className="grid grid-cols-4 gap-4">
              {Object.entries(selectedEval.metrics).map(([key, value]) => (
                <div key={key} className="p-4 bg-ink-50 rounded-lg text-center">
                  <p className="text-2xl font-bold text-ink-900">{value}%</p>
                  <p className="text-sm text-ink-500 capitalize">{key}</p>
                </div>
              ))}
            </div>

            {/* Summary */}
            <div className="grid grid-cols-3 gap-4">
              <div className="p-4 bg-success-500/10 rounded-lg">
                <div className="flex items-center gap-2 mb-2">
                  <CheckCircle size={18} className="text-success-500" />
                  <span className="font-medium text-ink-900">通过</span>
                </div>
                <p className="text-3xl font-bold text-success-500">{selectedEval.passed}</p>
              </div>
              <div className="p-4 bg-error-500/10 rounded-lg">
                <div className="flex items-center gap-2 mb-2">
                  <XCircle size={18} className="text-error-500" />
                  <span className="font-medium text-ink-900">失败</span>
                </div>
                <p className="text-3xl font-bold text-error-500">{selectedEval.failed}</p>
              </div>
              <div className="p-4 bg-accent-500/10 rounded-lg">
                <div className="flex items-center gap-2 mb-2">
                  <Activity size={18} className="text-accent-500" />
                  <span className="font-medium text-ink-900">平均延迟</span>
                </div>
                <p className="text-3xl font-bold text-accent-500">{selectedEval.avgLatency}ms</p>
              </div>
            </div>

            {/* Test Cases */}
            {selectedEval.results.length > 0 && (
              <div>
                <label className="block text-sm font-medium text-ink-700 mb-2">
                  测试用例详情
                </label>
                <Table>
                  <TableHeader>
                    <TableRow hover={false}>
                      <TableHead>用例</TableHead>
                      <TableHead>结果</TableHead>
                      <TableHead align="right">延迟</TableHead>
                      <TableHead align="right">分数</TableHead>
                      <TableHead>原因</TableHead>
                    </TableRow>
                  </TableHeader>
                  <TableBody>
                    {selectedEval.results.map((result, idx) => (
                      <TableRow key={idx}>
                        <TableCell className="font-medium text-ink-900">
                          {result.case}
                        </TableCell>
                        <TableCell>
                          {result.passed ? (
                            <Badge variant="success" size="sm">通过</Badge>
                          ) : (
                            <Badge variant="danger" size="sm">失败</Badge>
                          )}
                        </TableCell>
                        <TableCell align="right" className="font-mono">
                          {result.latency}ms
                        </TableCell>
                        <TableCell align="right">
                          <span className={`font-medium ${
                            result.score >= 90 ? 'text-success-500' :
                            result.score >= 70 ? 'text-warning-500' :
                            'text-error-500'
                          }`}>
                            {result.score}
                          </span>
                        </TableCell>
                        <TableCell className="text-ink-500">
                          {result.reason || '-'}
                        </TableCell>
                      </TableRow>
                    ))}
                  </TableBody>
                </Table>
              </div>
            )}
          </div>

          <ModalFooter>
            <Button variant="secondary" onClick={() => setSelectedEval(null)}>
              关闭
            </Button>
            <Button icon={<Play size={16} />}>
              重新运行
            </Button>
          </ModalFooter>
        </Modal>
      )}
    </div>
  )
}

// Prompt Library Component
function PromptLibrary({
  prompts,
  searchQuery,
  onSearchChange,
  onSelect,
}: {
  prompts: typeof import('@/lib/mockData').prompts
  searchQuery: string
  onSearchChange: (q: string) => void
  onSelect: (p: typeof prompts[0]) => void
}) {
  return (
    <>
      {/* Search */}
      <motion.div variants={item} className="flex items-center gap-4">
        <div className="flex-1 max-w-md">
          <Input
            placeholder="搜索 Prompt..."
            value={searchQuery}
            onChange={(e) => onSearchChange(e.target.value)}
            icon={<Search size={18} />}
          />
        </div>
      </motion.div>

      {/* Prompts Grid */}
      <motion.div variants={item} className="grid grid-cols-1 md:grid-cols-2 gap-4">
        {prompts.map(prompt => (
          <Card
            key={prompt.id}
            hover
            className="p-6 cursor-pointer group"
            onClick={() => onSelect(prompt)}
          >
            <div className="flex items-start justify-between mb-3">
              <div className="flex items-center gap-2">
                <div className={`w-2 h-2 rounded-full ${categoryLabels[prompt.category]?.color || 'bg-ink-400'}`} />
                <h3 className="font-semibold text-ink-900 group-hover:text-accent-500 transition-colors">
                  {prompt.name}
                </h3>
              </div>
              <Badge variant="neutral" size="sm">
                <GitBranch size={10} className="mr-1" />
                v{prompt.version}
              </Badge>
            </div>

            <p className="text-sm text-ink-500 mb-4 line-clamp-2">
              {prompt.description}
            </p>

            <div className="flex items-center justify-between">
              <div className="flex items-center gap-4 text-xs text-ink-400">
                <span className="flex items-center gap-1">
                  <Zap size={12} />
                  {formatNumber(prompt.usageCount)}
                </span>
                <span className="flex items-center gap-1">
                  <Star size={12} className="text-warning-500" />
                  {prompt.avgScore}
                </span>
              </div>
              <div className="flex items-center gap-1">
                <Badge variant="info" size="sm">
                  {categoryLabels[prompt.category]?.label || prompt.category}
                </Badge>
              </div>
            </div>

            {prompt.variables.length > 0 && (
              <div className="mt-3 pt-3 border-t border-ink-100">
                <div className="flex flex-wrap gap-1">
                  {prompt.variables.map(v => (
                    <Badge key={v} variant="neutral" size="sm">
                      {`{{${v}}}`}
                    </Badge>
                  ))}
                </div>
              </div>
            )}
          </Card>
        ))}
      </motion.div>
    </>
  )
}

// Partials List Component
function PartialsList({
  partials,
  searchQuery,
  onSearchChange,
  onSelect,
}: {
  partials: typeof promptPartials
  searchQuery: string
  onSearchChange: (q: string) => void
  onSelect: (p: typeof partials[0]) => void
}) {
  return (
    <>
      {/* Info */}
      <motion.div variants={item}>
        <Card className="p-4 bg-accent-500/5 border-accent-500/20">
          <div className="flex items-start gap-3">
            <Layers size={20} className="text-accent-500 shrink-0 mt-0.5" />
            <div>
              <h4 className="font-medium text-ink-900 mb-1">什么是 Prompt Partial?</h4>
              <p className="text-sm text-ink-600">
                Partial 是可复用的 Prompt 片段，可以通过 <code className="bg-white px-1 py-0.5 rounded text-accent-500">{'{{#include partial_name}}'}</code> 语法在多个 Prompt 中引用，实现 DRY (Don't Repeat Yourself) 原则。
              </p>
            </div>
          </div>
        </Card>
      </motion.div>

      {/* Search */}
      <motion.div variants={item} className="flex items-center gap-4">
        <div className="flex-1 max-w-md">
          <Input
            placeholder="搜索 Partial..."
            value={searchQuery}
            onChange={(e) => onSearchChange(e.target.value)}
            icon={<Search size={18} />}
          />
        </div>
      </motion.div>

      {/* Partials List */}
      <motion.div variants={item} className="space-y-4">
        {partials.map(partial => (
          <Card
            key={partial.id}
            hover
            className="p-6 cursor-pointer group"
            onClick={() => onSelect(partial)}
          >
            <div className="flex items-start justify-between">
              <div className="flex items-start gap-4">
                <div className="p-3 rounded-lg bg-accent-600/10 text-accent-600">
                  <Layers size={22} />
                </div>
                <div>
                  <div className="flex items-center gap-2 mb-1">
                    <code className="font-mono font-medium text-ink-900 group-hover:text-accent-500 transition-colors">
                      {partial.name}
                    </code>
                  </div>
                  <p className="text-sm text-ink-500 mb-2">{partial.description}</p>
                  <div className="flex items-center gap-4 text-xs text-ink-400">
                    <span className="flex items-center gap-1">
                      <User size={12} />
                      {partial.creatorName}
                    </span>
                    <span className="flex items-center gap-1">
                      <Clock size={12} />
                      {partial.createdAt}
                    </span>
                    <span className="flex items-center gap-1">
                      <FileText size={12} />
                      被 {partial.usedInPrompts.length} 个 Prompt 使用
                    </span>
                  </div>
                </div>
              </div>
              <div className="flex items-center gap-1 opacity-0 group-hover:opacity-100 transition-opacity">
                <button className="p-2 text-ink-400 hover:text-accent-500 hover:bg-accent-500/5 rounded-lg transition-colors">
                  <Copy size={18} />
                </button>
                <button className="p-2 text-ink-400 hover:text-warning-500 hover:bg-warning-500/5 rounded-lg transition-colors">
                  <Edit2 size={18} />
                </button>
              </div>
            </div>
          </Card>
        ))}
      </motion.div>
    </>
  )
}

// Evaluation List Component
function EvaluationList({
  evaluations,
  onSelect,
}: {
  evaluations: typeof promptEvaluations
  onSelect: (e: typeof evaluations[0]) => void
}) {
  return (
    <>
      {/* Stats */}
      <div className="grid grid-cols-2 md:grid-cols-4 gap-4">
        <motion.div variants={item}>
          <StatCard
            title="总测评次数"
            value={evaluations.length.toString()}
            icon={<BarChart3 size={20} />}
          />
        </motion.div>
        <motion.div variants={item}>
          <StatCard
            title="平均通过率"
            value={`${Math.round(evaluations.reduce((sum, e) => sum + (e.passed / e.testCases) * 100, 0) / evaluations.length)}%`}
            icon={<CheckCircle size={20} />}
          />
        </motion.div>
        <motion.div variants={item}>
          <StatCard
            title="平均延迟"
            value={`${Math.round(evaluations.reduce((sum, e) => sum + e.avgLatency, 0) / evaluations.length)}ms`}
            icon={<Activity size={20} />}
          />
        </motion.div>
        <motion.div variants={item}>
          <StatCard
            title="总测试用例"
            value={evaluations.reduce((sum, e) => sum + e.testCases, 0).toString()}
            icon={<FileText size={20} />}
          />
        </motion.div>
      </div>

      {/* Evaluations List */}
      <motion.div variants={item}>
        <Card className="overflow-hidden">
          <CardHeader
            action={
              <Button size="sm" icon={<Play size={16} />}>
                新建测评
              </Button>
            }
          >
            <CardTitle>测评历史</CardTitle>
          </CardHeader>
          <Table>
            <TableHeader>
              <TableRow hover={false}>
                <TableHead>Prompt</TableHead>
                <TableHead>运行时间</TableHead>
                <TableHead align="center">测试用例</TableHead>
                <TableHead align="center">通过/失败</TableHead>
                <TableHead align="right">平均延迟</TableHead>
                <TableHead align="right">准确率</TableHead>
                <TableHead align="center">操作</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {evaluations.map(evaluation => {
                const passRate = (evaluation.passed / evaluation.testCases) * 100
                return (
                  <TableRow
                    key={evaluation.id}
                    className="cursor-pointer"
                    onClick={() => onSelect(evaluation)}
                  >
                    <TableCell className="font-medium text-ink-900">
                      {evaluation.promptName}
                    </TableCell>
                    <TableCell className="text-ink-600">
                      {evaluation.runAt}
                    </TableCell>
                    <TableCell align="center">
                      {evaluation.testCases}
                    </TableCell>
                    <TableCell align="center">
                      <div className="flex items-center justify-center gap-2">
                        <span className="text-success-500 font-medium">{evaluation.passed}</span>
                        <span className="text-ink-300">/</span>
                        <span className="text-error-500 font-medium">{evaluation.failed}</span>
                      </div>
                    </TableCell>
                    <TableCell align="right" className="font-mono">
                      {evaluation.avgLatency}ms
                    </TableCell>
                    <TableCell align="right">
                      <div className="flex items-center justify-end gap-2">
                        <Progress
                          value={passRate}
                          max={100}
                          size="sm"
                          className="w-16"
                          variant={passRate >= 90 ? 'default' : 'warning'}
                        />
                        <span className={`text-sm font-medium ${
                          passRate >= 90 ? 'text-success-500' : 'text-warning-500'
                        }`}>
                          {passRate.toFixed(0)}%
                        </span>
                      </div>
                    </TableCell>
                    <TableCell align="center">
                      <Button variant="ghost" size="sm" icon={<Eye size={16} />}>
                        详情
                      </Button>
                    </TableCell>
                  </TableRow>
                )
              })}
            </TableBody>
          </Table>
        </Card>
      </motion.div>
    </>
  )
}
