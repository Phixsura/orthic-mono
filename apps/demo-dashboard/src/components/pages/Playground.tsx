import React, { useState, useRef, useEffect, useMemo } from 'react'
import { motion, AnimatePresence } from 'framer-motion'
import {
  MessageSquare,
  GitCompare,
  FlaskConical,
  Send,
  Loader2,
  Settings2,
  Plus,
  Trash2,
  Copy,
  RotateCcw,
  ChevronDown,
  Sparkles,
  Zap,
  Clock,
  DollarSign,
  CheckCircle,
  XCircle,
  Play,
  Pause,
  BarChart3,
  Lock,
  Info,
} from 'lucide-react'
import { Card, CardHeader, CardTitle, CardContent } from '@/components/ui/Card'
import { Button } from '@/components/ui/Button'
import { Badge } from '@/components/ui/Badge'
import { Input, Select, Textarea } from '@/components/ui/Input'
import { Tabs } from '@/components/ui/Tabs'
import { PageHeader } from '@/components/layout/PageHeader'
import { formatNumber } from '@/lib/utils'
import { endpoints as allEndpoints } from '@/lib/mockData'
import { useUser, useRoleAccess } from '@/contexts/UserContext'

const container = {
  hidden: { opacity: 0 },
  show: {
    opacity: 1,
    transition: { staggerChildren: 0.05 },
  },
}

const item = {
  hidden: { opacity: 0, y: 16 },
  show: { opacity: 1, y: 0 },
}

interface Message {
  role: 'user' | 'assistant'
  content: string
  model?: string
  tokens?: number
  latency?: number
}

interface EvalCase {
  id: string
  input: string
  expected: string
  status: 'pending' | 'running' | 'pass' | 'fail'
  output?: string
  score?: number
}

// 获取用户可用的 Endpoints
function useAvailableEndpoints() {
  const { user } = useUser()
  const { isExecutive, isManager } = useRoleAccess()

  return useMemo(() => {
    if (isExecutive) {
      // 高管：所有 Endpoints
      return allEndpoints
    } else if (isManager) {
      // 部门负责人：本部门所有
      return allEndpoints.filter(ep => ep.dept === user?.dept)
    } else {
      // 员工：只有被授权的
      return allEndpoints.filter(ep => ep.authorizedUsers?.includes(user?.email || ''))
    }
  }, [user, isExecutive, isManager])
}

export function Playground() {
  const { user } = useUser()
  const { isExecutive, isManager } = useRoleAccess()
  const availableEndpoints = useAvailableEndpoints()
  const [activeTab, setActiveTab] = useState('chat')

  const tabs = [
    { id: 'chat', label: '对话测试', icon: <MessageSquare size={16} /> },
    { id: 'compare', label: '模型对比', icon: <GitCompare size={16} /> },
    { id: 'eval', label: '批量评测', icon: <FlaskConical size={16} /> },
  ]

  const isEmployee = !isExecutive && !isManager

  return (
    <div className="h-[calc(100vh-120px)] flex flex-col">
      <PageHeader
        title="Playground"
        description={
          <div className="flex items-center gap-2">
            <span>测试和评估模型性能</span>
            {isEmployee && (
              <Badge variant="success" size="sm">
                <Lock size={12} className="mr-1" />
                {availableEndpoints.length} 个已授权 Endpoint
              </Badge>
            )}
          </div>
        }
        tabs={<Tabs tabs={tabs} activeTab={activeTab} onChange={setActiveTab} className="mt-4" />}
      />

      {/* Permission Info for Employee */}
      {isEmployee && availableEndpoints.length === 0 && (
        <div className="mb-4 p-4 bg-warning-500/5 border border-warning-500/20 rounded-lg">
          <div className="flex items-start gap-3">
            <Info size={18} className="text-warning-500 shrink-0 mt-0.5" />
            <div className="text-sm text-ink-600">
              <span>您尚未被授权使用任何 Endpoint。请联系部门负责人获取授权后再使用 Playground</span>
            </div>
          </div>
        </div>
      )}

      <motion.div
        key={activeTab}
        variants={container}
        initial="hidden"
        animate="show"
        className="flex-1 min-h-0"
      >
        {activeTab === 'chat' && <ChatPlayground availableEndpoints={availableEndpoints} />}
        {activeTab === 'compare' && <ComparePlayground availableEndpoints={availableEndpoints} />}
        {activeTab === 'eval' && <EvalPlayground availableEndpoints={availableEndpoints} />}
      </motion.div>
    </div>
  )
}

interface PlaygroundProps {
  availableEndpoints: typeof allEndpoints
}

function ChatPlayground({ availableEndpoints }: PlaygroundProps) {
  const [messages, setMessages] = useState<Message[]>([])
  const [input, setInput] = useState('')
  const [isLoading, setIsLoading] = useState(false)
  const [endpoint, setEndpoint] = useState(availableEndpoints[0]?.name || '')
  const [showSettings, setShowSettings] = useState(false)
  const [settings, setSettings] = useState({
    temperature: 0.7,
    maxTokens: 2048,
    topP: 1,
    systemPrompt: 'You are a helpful assistant.',
  })
  const messagesEndRef = useRef<HTMLDivElement>(null)

  // 转换为 Select 需要的格式
  const endpointOptions = availableEndpoints.map(ep => ({
    value: ep.name,
    label: `${ep.name} (${ep.model})`,
  }))

  useEffect(() => {
    messagesEndRef.current?.scrollIntoView({ behavior: 'smooth' })
  }, [messages])

  const currentEndpoint = availableEndpoints.find(ep => ep.name === endpoint)

  const handleSend = async () => {
    if (!input.trim() || isLoading || !endpoint) return

    const userMessage: Message = { role: 'user', content: input }
    setMessages((prev) => [...prev, userMessage])
    setInput('')
    setIsLoading(true)

    // Simulate API call
    setTimeout(() => {
      const assistantMessage: Message = {
        role: 'assistant',
        content: `This is a simulated response from ${endpoint} (${currentEndpoint?.model}). In production, this would call the actual LLM API through the gateway.\n\nYour message was: "${userMessage.content}"`,
        model: currentEndpoint?.model,
        tokens: Math.floor(Math.random() * 500) + 100,
        latency: Math.floor(Math.random() * 2000) + 500,
      }
      setMessages((prev) => [...prev, assistantMessage])
      setIsLoading(false)
    }, 1500)
  }

  const handleClear = () => {
    setMessages([])
  }

  return (
    <motion.div variants={item} className="flex h-full gap-4">
      {/* Chat Area */}
      <div className="flex-1 flex flex-col">
        <Card className="flex-1 flex flex-col overflow-hidden">
          {/* Messages */}
          <div className="flex-1 overflow-y-auto p-4 space-y-4">
            {messages.length === 0 ? (
              <div className="h-full flex flex-col items-center justify-center text-ink-400">
                <Sparkles size={48} className="mb-4 opacity-50" />
                <p className="text-lg font-medium">开始对话</p>
                <p className="text-sm">输入消息测试模型响应</p>
              </div>
            ) : (
              messages.map((msg, idx) => (
                <div
                  key={idx}
                  className={`flex ${msg.role === 'user' ? 'justify-end' : 'justify-start'}`}
                >
                  <div
                    className={`max-w-[80%] rounded-2xl px-4 py-3 ${
                      msg.role === 'user'
                        ? 'bg-accent-500 text-white'
                        : 'bg-ink-100 text-ink-900'
                    }`}
                  >
                    <p className="whitespace-pre-wrap">{msg.content}</p>
                    {msg.role === 'assistant' && (
                      <div className="flex items-center gap-3 mt-2 pt-2 border-t border-ink-200/50 text-xs text-ink-500">
                        <span className="flex items-center gap-1">
                          <Zap size={12} />
                          {msg.tokens} tokens
                        </span>
                        <span className="flex items-center gap-1">
                          <Clock size={12} />
                          {msg.latency}ms
                        </span>
                      </div>
                    )}
                  </div>
                </div>
              ))
            )}
            {isLoading && (
              <div className="flex justify-start">
                <div className="bg-ink-100 rounded-2xl px-4 py-3">
                  <Loader2 className="w-5 h-5 animate-spin text-ink-400" />
                </div>
              </div>
            )}
            <div ref={messagesEndRef} />
          </div>

          {/* Input */}
          <div className="p-4 border-t border-ink-100">
            <div className="flex items-center gap-2 mb-3">
              <Select
                value={endpoint}
                onChange={(e) => setEndpoint(e.target.value)}
                options={endpointOptions}
                className="w-64"
                disabled={availableEndpoints.length === 0}
              />
              <Button
                variant="ghost"
                size="sm"
                icon={<Settings2 size={16} />}
                onClick={() => setShowSettings(!showSettings)}
              >
                参数
              </Button>
              <div className="flex-1" />
              <Button variant="ghost" size="sm" icon={<RotateCcw size={16} />} onClick={handleClear}>
                清空
              </Button>
            </div>
            <div className="flex gap-2">
              <Textarea
                value={input}
                onChange={(e) => setInput(e.target.value)}
                placeholder={availableEndpoints.length === 0 ? "请先获取 Endpoint 授权..." : "输入消息..."}
                className="flex-1 min-h-[80px] resize-none"
                disabled={availableEndpoints.length === 0}
                onKeyDown={(e) => {
                  if (e.key === 'Enter' && !e.shiftKey) {
                    e.preventDefault()
                    handleSend()
                  }
                }}
              />
              <Button
                onClick={handleSend}
                disabled={!input.trim() || isLoading || availableEndpoints.length === 0}
                className="self-end"
                icon={isLoading ? <Loader2 className="animate-spin" size={16} /> : <Send size={16} />}
              >
                发送
              </Button>
            </div>
          </div>
        </Card>
      </div>

      {/* Settings Panel */}
      <AnimatePresence>
        {showSettings && (
          <motion.div
            initial={{ opacity: 0, x: 20 }}
            animate={{ opacity: 1, x: 0 }}
            exit={{ opacity: 0, x: 20 }}
            className="w-72"
          >
            <Card className="p-4 h-full">
              <h3 className="font-semibold text-ink-900 mb-4">模型参数</h3>
              <div className="space-y-4">
                <div>
                  <label className="block text-sm font-medium text-ink-700 mb-1">
                    Temperature: {settings.temperature}
                  </label>
                  <input
                    type="range"
                    min="0"
                    max="2"
                    step="0.1"
                    value={settings.temperature}
                    onChange={(e) =>
                      setSettings((prev) => ({ ...prev, temperature: parseFloat(e.target.value) }))
                    }
                    className="w-full"
                  />
                </div>
                <div>
                  <label className="block text-sm font-medium text-ink-700 mb-1">
                    Max Tokens: {settings.maxTokens}
                  </label>
                  <input
                    type="range"
                    min="256"
                    max="8192"
                    step="256"
                    value={settings.maxTokens}
                    onChange={(e) =>
                      setSettings((prev) => ({ ...prev, maxTokens: parseInt(e.target.value) }))
                    }
                    className="w-full"
                  />
                </div>
                <div>
                  <label className="block text-sm font-medium text-ink-700 mb-1">
                    Top P: {settings.topP}
                  </label>
                  <input
                    type="range"
                    min="0"
                    max="1"
                    step="0.05"
                    value={settings.topP}
                    onChange={(e) =>
                      setSettings((prev) => ({ ...prev, topP: parseFloat(e.target.value) }))
                    }
                    className="w-full"
                  />
                </div>
                <Textarea
                  label="System Prompt"
                  value={settings.systemPrompt}
                  onChange={(e) => setSettings((prev) => ({ ...prev, systemPrompt: e.target.value }))}
                  rows={4}
                />
              </div>
            </Card>
          </motion.div>
        )}
      </AnimatePresence>
    </motion.div>
  )
}

function ComparePlayground({ availableEndpoints }: PlaygroundProps) {
  const [input, setInput] = useState('')
  const [isLoading, setIsLoading] = useState(false)
  const [selectedEndpoints, setSelectedEndpoints] = useState<string[]>(
    availableEndpoints.slice(0, 2).map(ep => ep.name)
  )
  const [responses, setResponses] = useState<Record<string, Message | null>>({})

  // 转换为可用的选项格式
  const endpointOptions = availableEndpoints.map(ep => ({
    value: ep.name,
    label: ep.name,
    model: ep.model,
  }))

  const handleCompare = () => {
    if (!input.trim() || isLoading || selectedEndpoints.length === 0) return
    setIsLoading(true)
    setResponses({})

    // Simulate parallel API calls
    selectedEndpoints.forEach((epName) => {
      const ep = availableEndpoints.find(e => e.name === epName)
      const delay = Math.floor(Math.random() * 2000) + 500
      setTimeout(() => {
        setResponses((prev) => ({
          ...prev,
          [epName]: {
            role: 'assistant',
            content: `Response from ${epName} (${ep?.model}):\n\nThis is a simulated response demonstrating how the model would answer your question. The actual response would vary based on the model's capabilities and training.\n\nYour input: "${input}"`,
            model: ep?.model,
            tokens: Math.floor(Math.random() * 500) + 100,
            latency: delay,
          },
        }))
      }, delay)
    })

    setTimeout(() => setIsLoading(false), 2500)
  }

  const addEndpoint = () => {
    const available = endpointOptions.filter((ep) => !selectedEndpoints.includes(ep.value))
    if (available.length > 0) {
      setSelectedEndpoints([...selectedEndpoints, available[0].value])
    }
  }

  const removeEndpoint = (epName: string) => {
    if (selectedEndpoints.length > 1) {
      setSelectedEndpoints(selectedEndpoints.filter((e) => e !== epName))
      setResponses((prev) => {
        const next = { ...prev }
        delete next[epName]
        return next
      })
    }
  }

  if (availableEndpoints.length === 0) {
    return (
      <motion.div variants={item} className="flex items-center justify-center h-full">
        <div className="text-center text-ink-400">
          <GitCompare size={48} className="mx-auto mb-4 opacity-50" />
          <p className="text-lg font-medium">无可用 Endpoint</p>
          <p className="text-sm">请先获取 Endpoint 授权</p>
        </div>
      </motion.div>
    )
  }

  return (
    <motion.div variants={item} className="flex flex-col h-full gap-4">
      {/* Input */}
      <Card className="p-4">
        <div className="flex gap-2">
          <Textarea
            value={input}
            onChange={(e) => setInput(e.target.value)}
            placeholder="输入测试问题，同时发送给多个 Endpoint 对比..."
            className="flex-1 min-h-[60px] resize-none"
          />
          <Button
            onClick={handleCompare}
            disabled={!input.trim() || isLoading || selectedEndpoints.length === 0}
            className="self-end"
            icon={isLoading ? <Loader2 className="animate-spin" size={16} /> : <Send size={16} />}
          >
            对比
          </Button>
        </div>
      </Card>

      {/* Endpoint Responses */}
      <div className="flex-1 grid gap-4" style={{ gridTemplateColumns: `repeat(${Math.min(selectedEndpoints.length + (selectedEndpoints.length < availableEndpoints.length && selectedEndpoints.length < 4 ? 1 : 0), 4)}, 1fr)` }}>
        {selectedEndpoints.map((epName) => {
          const epInfo = availableEndpoints.find((ep) => ep.name === epName)
          const response = responses[epName]

          return (
            <Card key={epName} className="flex flex-col overflow-hidden">
              <div className="p-3 border-b border-ink-100 flex items-center justify-between">
                <div className="flex items-center gap-2">
                  <Select
                    value={epName}
                    onChange={(e) => {
                      const idx = selectedEndpoints.indexOf(epName)
                      const newEndpoints = [...selectedEndpoints]
                      newEndpoints[idx] = e.target.value
                      setSelectedEndpoints(newEndpoints)
                    }}
                    options={endpointOptions.map((ep) => ({ value: ep.value, label: ep.label }))}
                    className="w-40"
                  />
                  <Badge variant="secondary" size="sm">
                    {epInfo?.model}
                  </Badge>
                </div>
                {selectedEndpoints.length > 1 && (
                  <Button
                    variant="ghost"
                    size="sm"
                    icon={<Trash2 size={14} />}
                    onClick={() => removeEndpoint(epName)}
                    className="text-ink-400 hover:text-error-500"
                  />
                )}
              </div>
              <div className="flex-1 p-4 overflow-y-auto">
                {isLoading && !response ? (
                  <div className="flex items-center justify-center h-full">
                    <Loader2 className="w-6 h-6 animate-spin text-ink-400" />
                  </div>
                ) : response ? (
                  <div>
                    <p className="whitespace-pre-wrap text-ink-700">{response.content}</p>
                    <div className="flex items-center gap-4 mt-4 pt-4 border-t border-ink-100 text-xs text-ink-500">
                      <span className="flex items-center gap-1">
                        <Zap size={12} />
                        {response.tokens} tokens
                      </span>
                      <span className="flex items-center gap-1">
                        <Clock size={12} />
                        {response.latency}ms
                      </span>
                      <span className="flex items-center gap-1">
                        <DollarSign size={12} />
                        ${((response.tokens || 0) * 0.00003).toFixed(4)}
                      </span>
                    </div>
                  </div>
                ) : (
                  <div className="flex flex-col items-center justify-center h-full text-ink-400">
                    <GitCompare size={32} className="mb-2 opacity-50" />
                    <p className="text-sm">等待输入</p>
                  </div>
                )}
              </div>
            </Card>
          )
        })}

        {selectedEndpoints.length < 4 && selectedEndpoints.length < availableEndpoints.length && (
          <Card
            className="flex items-center justify-center border-dashed border-2 border-ink-200 cursor-pointer hover:border-accent-500 hover:bg-accent-500/5 transition-colors"
            onClick={addEndpoint}
          >
            <div className="text-center text-ink-400">
              <Plus size={24} className="mx-auto mb-2" />
              <p className="text-sm">添加 Endpoint</p>
            </div>
          </Card>
        )}
      </div>
    </motion.div>
  )
}

function EvalPlayground({ availableEndpoints }: PlaygroundProps) {
  const [cases, setCases] = useState<EvalCase[]>([
    { id: '1', input: '1+1等于多少?', expected: '2', status: 'pending' },
    { id: '2', input: '中国的首都是哪里?', expected: '北京', status: 'pending' },
    { id: '3', input: 'Python是什么类型的语言?', expected: '编程语言', status: 'pending' },
  ])
  const [isRunning, setIsRunning] = useState(false)
  const [endpoint, setEndpoint] = useState(availableEndpoints[0]?.name || '')
  const [showAddCase, setShowAddCase] = useState(false)
  const [newCase, setNewCase] = useState({ input: '', expected: '' })

  const endpointOptions = availableEndpoints.map(ep => ({
    value: ep.name,
    label: `${ep.name} (${ep.model})`,
  }))

  const runEval = async () => {
    if (!endpoint || availableEndpoints.length === 0) return

    setIsRunning(true)
    setCases((prev) => prev.map((c) => ({ ...c, status: 'pending' as const, output: undefined, score: undefined })))

    for (let i = 0; i < cases.length; i++) {
      setCases((prev) =>
        prev.map((c, idx) => (idx === i ? { ...c, status: 'running' as const } : c))
      )

      await new Promise((resolve) => setTimeout(resolve, 1000))

      const passed = Math.random() > 0.3
      const score = passed ? Math.floor(Math.random() * 20) + 80 : Math.floor(Math.random() * 50) + 20

      setCases((prev) =>
        prev.map((c, idx) =>
          idx === i
            ? {
                ...c,
                status: passed ? ('pass' as const) : ('fail' as const),
                output: `模型回答: ${c.expected}${passed ? '' : ' (部分匹配)'}`,
                score,
              }
            : c
        )
      )
    }

    setIsRunning(false)
  }

  const addCase = () => {
    if (newCase.input && newCase.expected) {
      setCases([
        ...cases,
        { id: Date.now().toString(), input: newCase.input, expected: newCase.expected, status: 'pending' },
      ])
      setNewCase({ input: '', expected: '' })
      setShowAddCase(false)
    }
  }

  const removeCase = (id: string) => {
    setCases(cases.filter((c) => c.id !== id))
  }

  const stats = {
    total: cases.length,
    pass: cases.filter((c) => c.status === 'pass').length,
    fail: cases.filter((c) => c.status === 'fail').length,
    pending: cases.filter((c) => c.status === 'pending' || c.status === 'running').length,
    avgScore:
      cases.filter((c) => c.score).reduce((acc, c) => acc + (c.score || 0), 0) /
        (cases.filter((c) => c.score).length || 1) || 0,
  }

  if (availableEndpoints.length === 0) {
    return (
      <motion.div variants={item} className="flex items-center justify-center h-full">
        <div className="text-center text-ink-400">
          <FlaskConical size={48} className="mx-auto mb-4 opacity-50" />
          <p className="text-lg font-medium">无可用 Endpoint</p>
          <p className="text-sm">请先获取 Endpoint 授权</p>
        </div>
      </motion.div>
    )
  }

  return (
    <motion.div variants={item} className="flex flex-col h-full gap-4">
      {/* Controls */}
      <Card className="p-4">
        <div className="flex items-center justify-between">
          <div className="flex items-center gap-4">
            <Select
              value={endpoint}
              onChange={(e) => setEndpoint(e.target.value)}
              options={endpointOptions}
              className="w-64"
            />
            <div className="flex items-center gap-6 text-sm">
              <span className="text-ink-500">
                共 <strong className="text-ink-900">{stats.total}</strong> 条用例
              </span>
              <span className="text-success-500">
                通过 <strong>{stats.pass}</strong>
              </span>
              <span className="text-error-500">
                失败 <strong>{stats.fail}</strong>
              </span>
              {stats.avgScore > 0 && (
                <span className="text-accent-500">
                  平均分 <strong>{stats.avgScore.toFixed(1)}</strong>
                </span>
              )}
            </div>
          </div>
          <div className="flex items-center gap-2">
            <Button variant="secondary" icon={<Plus size={16} />} onClick={() => setShowAddCase(true)}>
              添加用例
            </Button>
            <Button
              onClick={runEval}
              disabled={isRunning || cases.length === 0}
              icon={isRunning ? <Pause size={16} /> : <Play size={16} />}
            >
              {isRunning ? '运行中...' : '开始评测'}
            </Button>
          </div>
        </div>
      </Card>

      {/* Cases Table */}
      <Card className="flex-1 overflow-hidden">
        <div className="overflow-auto h-full">
          <table className="w-full">
            <thead className="sticky top-0 bg-ink-50 border-b border-ink-200">
              <tr>
                <th className="text-left p-4 text-sm font-medium text-ink-500 w-12">#</th>
                <th className="text-left p-4 text-sm font-medium text-ink-500">输入</th>
                <th className="text-left p-4 text-sm font-medium text-ink-500 w-48">预期输出</th>
                <th className="text-left p-4 text-sm font-medium text-ink-500 w-48">实际输出</th>
                <th className="text-left p-4 text-sm font-medium text-ink-500 w-24">得分</th>
                <th className="text-left p-4 text-sm font-medium text-ink-500 w-24">状态</th>
                <th className="p-4 w-12"></th>
              </tr>
            </thead>
            <tbody className="divide-y divide-ink-100">
              {cases.map((c, idx) => (
                <tr key={c.id} className="hover:bg-ink-50">
                  <td className="p-4 text-sm text-ink-500">{idx + 1}</td>
                  <td className="p-4 text-sm text-ink-900">{c.input}</td>
                  <td className="p-4 text-sm text-ink-700">{c.expected}</td>
                  <td className="p-4 text-sm text-ink-700">{c.output || '-'}</td>
                  <td className="p-4">
                    {c.score !== undefined && (
                      <span
                        className={`text-sm font-medium ${
                          c.score >= 80
                            ? 'text-success-500'
                            : c.score >= 60
                            ? 'text-warning-500'
                            : 'text-error-500'
                        }`}
                      >
                        {c.score}
                      </span>
                    )}
                  </td>
                  <td className="p-4">
                    {c.status === 'pending' && (
                      <Badge variant="secondary" size="sm">
                        待运行
                      </Badge>
                    )}
                    {c.status === 'running' && (
                      <Badge variant="info" size="sm" className="flex items-center gap-1">
                        <Loader2 size={12} className="animate-spin" />
                        运行中
                      </Badge>
                    )}
                    {c.status === 'pass' && (
                      <Badge variant="success" size="sm" className="flex items-center gap-1">
                        <CheckCircle size={12} />
                        通过
                      </Badge>
                    )}
                    {c.status === 'fail' && (
                      <Badge variant="error" size="sm" className="flex items-center gap-1">
                        <XCircle size={12} />
                        失败
                      </Badge>
                    )}
                  </td>
                  <td className="p-4">
                    <Button
                      variant="ghost"
                      size="sm"
                      icon={<Trash2 size={14} />}
                      onClick={() => removeCase(c.id)}
                      className="text-ink-400 hover:text-error-500"
                    />
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </Card>

      {/* Add Case Modal */}
      <AnimatePresence>
        {showAddCase && (
          <motion.div
            initial={{ opacity: 0 }}
            animate={{ opacity: 1 }}
            exit={{ opacity: 0 }}
            className="fixed inset-0 bg-black/50 flex items-center justify-center z-50"
            onClick={() => setShowAddCase(false)}
          >
            <motion.div
              initial={{ scale: 0.95 }}
              animate={{ scale: 1 }}
              exit={{ scale: 0.95 }}
              className="bg-white rounded-2xl p-6 w-[480px] shadow-lg"
              onClick={(e) => e.stopPropagation()}
            >
              <h3 className="text-lg font-semibold text-ink-900 mb-4">添加评测用例</h3>
              <div className="space-y-4">
                <Textarea
                  label="输入 (问题)"
                  value={newCase.input}
                  onChange={(e) => setNewCase((prev) => ({ ...prev, input: e.target.value }))}
                  placeholder="输入测试问题..."
                  rows={3}
                />
                <Input
                  label="预期输出 (关键词)"
                  value={newCase.expected}
                  onChange={(e) => setNewCase((prev) => ({ ...prev, expected: e.target.value }))}
                  placeholder="预期回答应包含的关键词..."
                />
              </div>
              <div className="flex justify-end gap-2 mt-6">
                <Button variant="secondary" onClick={() => setShowAddCase(false)}>
                  取消
                </Button>
                <Button onClick={addCase} disabled={!newCase.input || !newCase.expected}>
                  添加
                </Button>
              </div>
            </motion.div>
          </motion.div>
        )}
      </AnimatePresence>
    </motion.div>
  )
}
